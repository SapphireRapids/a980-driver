//! 后台 HID 工作线程：独占设备句柄，串行收发，UI 只跟它通过 channel 说话。
//!
//! - UI → worker：`WorkerCmd`（读快照、写设置、连接/断开…）
//! - worker → UI：`WorkerEvent`（快照变化、写结果、Toast 消息）
//! - worker 通过 `Waker` 唤醒 UI（空闲时 UI 零重绘）。
//!
//! 写操作全部在这里完成"写 → 读回 → 比对"；不通过就报错，不报成功。

use a980_core::experiment::{self, MacroStep};
use a980_core::hid::{self, Mouse};
use a980_core::model::{LedEffect, Snapshot};
use a980_core::proto;
use a980_core::tg;
use cpui::Waker;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// 一条写给设备的写操作
#[derive(Clone, Debug)]
pub enum WriteCmd {
    SetDpi { x: Vec<u16>, y: Vec<u16>, stage: u8 },
    SetRate { usb: u8, rate: u8 },
    SetButton { btn: u8, code: u8, data: Vec<u8> },
    SetLedEffect { region: u8, effect: u8, flag: u8, speed: u8, colors: Vec<[u8; 3]> },
    SetLedBright { region: u8, bright: u8 },
    SetLcdLang { lang: u8 },
    SetLcdBright { bright: u8 },
    SetProfile { id: u8 },
    FactoryReset,
}

/// 实验性写入（需在设置里允许；调用方负责二次确认）
#[derive(Clone, Debug)]
pub enum ExperimentalCmd {
    /// 写宏：name + 事件步骤（编码在 worker 内）
    WriteMacro { id: u8, name: String, steps: Vec<MacroStep> },
    DeleteMacro { id: u8 },
    /// 写宏原始字节（调试/导入）
    WriteMacroRaw { id: u8, name: String, data: Vec<u8> },
    /// 尝试写 LCD 亮度（本机固件 1.2.1 返回 0x05）
    SetLcdBright { bright: u8 },
}

#[derive(Debug)]
pub enum WorkerCmd {
    /// 重新全量读一遍（连上就重读，没连就尝试连）
    Refresh,
    /// 强制重新探测接口并连接
    Reconnect,
    /// 忘掉上次的接口并重连
    ForgetInterface,
    /// 手动断开（之后不再自动重连，直到 Connect）
    Disconnect,
    /// 手动连接
    Connect,
    /// 写操作
    Write(WriteCmd),
    /// 实验性写入
    Experimental(ExperimentalCmd),
    /// 读某个宏的原始数据（实验性编辑用）
    LoadMacro { id: u8 },
    /// 退出线程
    Shutdown,
}

#[derive(Debug)]
pub enum WorkerEvent {
    /// 新的快照
    Snapshot(Snapshot),
    /// 向 UI 报一条消息（成功/错误 toast 用）
    Notice { text: String, ok: bool },
    /// 某个宏的原始数据（LoadMacro 的应答）
    MacroData { id: u8, data: Vec<u8> },
}

const LOG_CAP: usize = 400;

/// 给 worker 的句柄（UI 持有）
pub struct WorkerHandle {
    pub tx: Sender<WorkerCmd>,
    pub rx: Receiver<WorkerEvent>,
}

/// 启动后台线程，返回句柄。`waker` 在首次 `ui.waker()` 可用后通过 [`WorkerHandle::set_waker`] 传入。
pub fn spawn(initial_manual_disconnect: bool) -> WorkerHandle {
    let (cmd_tx, cmd_rx) = channel::<WorkerCmd>();
    let (evt_tx, evt_rx) = channel::<WorkerEvent>();
    std::thread::Builder::new()
        .name("a980-hid".into())
        .spawn(move || worker_main(cmd_rx, evt_tx, initial_manual_disconnect))
        .expect("spawn a980-hid worker");
    WorkerHandle { tx: cmd_tx, rx: evt_rx }
}

/// 把唤醒器送进 worker（UI 首帧 `ui.waker()` 后调用一次）
pub fn send_waker(tx: &Sender<WorkerCmd>, waker: Waker) {
    // 用一条特殊通道：复用 Shutdown 不行，所以 worker 另开一个 waker 槽；见 worker_main 外的
    // WAKER 全局（Mutex<Option<Waker>>），首帧只设一次。
    set_global_waker(waker);
    let _ = tx;
}

static WAKER: std::sync::Mutex<Option<Waker>> = std::sync::Mutex::new(None);

fn set_global_waker(w: Waker) {
    if let Ok(mut g) = WAKER.lock() {
        if g.is_none() {
            *g = Some(w);
        }
    }
}

fn wake() {
    if let Ok(g) = WAKER.lock() {
        if let Some(w) = g.as_ref() {
            w.wake();
        }
    }
}

struct State {
    mouse: Option<Mouse>,
    known: Option<String>,
    snap: Snapshot,
    log: Vec<String>,
    problem: Option<String>,
    manual_disconnect: bool,
    evt_tx: Sender<WorkerEvent>,
}

impl State {
    fn push_log(&mut self, s: String) {
        self.log.push(s);
        if self.log.len() > LOG_CAP {
            let drop = self.log.len() - LOG_CAP;
            self.log.drain(0..drop);
        }
    }

    fn tail_log(&self, n: usize) -> Vec<String> {
        let start = self.log.len().saturating_sub(n);
        self.log[start..].to_vec()
    }

    fn current(&self) -> Snapshot {
        let mut s = self.snap.clone();
        match &self.mouse {
            Some(m) => {
                s.connected = true;
                s.interface = m.tag.clone();
                s.problem = None;
            }
            None => {
                s.connected = false;
                s.problem = self.problem.clone();
            }
        }
        s.busy = false;
        s.log = self.tail_log(150);
        s
    }

    fn emit_snapshot(&self) {
        let _ = self.evt_tx.send(WorkerEvent::Snapshot(self.current()));
        wake();
    }

    fn notice(&self, text: impl Into<String>, ok: bool) {
        let _ = self.evt_tx.send(WorkerEvent::Notice { text: text.into(), ok });
        wake();
    }

    fn try_connect_now(&mut self) -> Result<Mouse, String> {
        let r = hid::try_connect(&mut self.log, self.known.clone());
        if self.log.len() > LOG_CAP {
            let drop = self.log.len() - LOG_CAP;
            self.log.drain(0..drop);
        }
        r
    }

    fn attach(&mut self, m: Mouse) {
        let (tag, path, pid) = (m.tag.clone(), m.path.clone(), m.pid);
        self.known = Some(path.clone());
        hid::save_last_path(&path);
        self.mouse = Some(m);
        self.problem = None;
        self.manual_disconnect = false;
        let mut log_tmp = Vec::new();
        if let Some(m) = self.mouse.as_ref() {
            let snap = proto::read_all(&m.tg(), &tag, pid, &mut log_tmp);
            self.snap = snap;
        }
        for l in log_tmp {
            self.push_log(l);
        }
        self.emit_snapshot();
    }

    fn with_mouse<T>(&mut self, f: impl FnOnce(&tg::Tg) -> Result<T, String>) -> Result<T, String> {
        let m = self.mouse.as_ref().ok_or_else(|| "鼠标没连上".to_string())?;
        match f(&m.tg()) {
            Ok(v) => Ok(v),
            Err(e) => {
                self.push_log(format!("操作失败：{}", e));
                if tg::is_gone(&e) {
                    self.mouse = None;
                    self.problem = Some(e.clone());
                }
                Err(e)
            }
        }
    }

    fn read_all(&mut self) {
        let tag = match &self.mouse {
            Some(m) => (m.tag.clone(), m.pid),
            None => return,
        };
        let mut log_tmp = Vec::new();
        if let Some(m) = self.mouse.as_ref() {
            self.snap = proto::read_all(&m.tg(), &tag.0, tag.1, &mut log_tmp);
        }
        for l in log_tmp {
            self.push_log(l);
        }
        self.emit_snapshot();
    }
}

fn worker_main(cmd_rx: Receiver<WorkerCmd>, evt_tx: Sender<WorkerEvent>, manual_disconnect: bool) {
    let mut st = State {
        mouse: None,
        known: hid::load_last_path(),
        snap: Snapshot::default(),
        log: Vec::new(),
        problem: None,
        manual_disconnect,
        evt_tx,
    };

    // 首次：尝试连接（用户没手动断开的话）
    if !st.manual_disconnect {
        match st.try_connect_now() {
            Ok(m) => st.attach(m),
            Err(e) => {
                st.problem = Some(e);
                st.emit_snapshot();
            }
        }
    } else {
        st.snap.manual_disconnect = true;
        st.emit_snapshot();
    }

    loop {
        // 没连着：等 1 秒超时去自动重连；连着：阻塞等命令，零 CPU
        let msg = if st.mouse.is_none() && !st.manual_disconnect {
            match cmd_rx.recv_timeout(Duration::from_secs(1)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => {
                    if let Ok(m) = st.try_connect_now() {
                        st.attach(m);
                    }
                    None
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match cmd_rx.recv() {
                Ok(c) => Some(c),
                Err(_) => break,
            }
        };
        let Some(cmd) = msg else { continue };
        match cmd {
            WorkerCmd::LoadMacro { id } => {
                let res = st.with_mouse(|tg| proto::macro_data(tg, id));
                match res {
                    Ok(data) => {
                        let _ = st.evt_tx.send(WorkerEvent::MacroData { id, data });
                        wake();
                    }
                    Err(e) => {
                        st.notice(format!("读取宏 {} 失败：{}", id, e), false);
                        st.emit_snapshot();
                    }
                }
            }
            WorkerCmd::Shutdown => break,
            WorkerCmd::Refresh => {
                if st.mouse.is_none() {
                    if st.manual_disconnect {
                        st.emit_snapshot();
                    } else {
                        match st.try_connect_now() {
                            Ok(m) => st.attach(m),
                            Err(e) => {
                                st.problem = Some(e);
                                st.emit_snapshot();
                            }
                        }
                    }
                } else {
                    st.read_all();
                }
            }
            WorkerCmd::Reconnect | WorkerCmd::Connect => {
                st.manual_disconnect = false;
                st.mouse = None;
                match st.try_connect_now() {
                    Ok(m) => {
                        st.attach(m);
                        st.notice("已连接", true);
                    }
                    Err(e) => {
                        st.problem = Some(e.clone());
                        st.emit_snapshot();
                        st.notice(format!("连不上：{}", e), false);
                    }
                }
            }
            WorkerCmd::ForgetInterface => {
                hid::forget_last_path();
                st.mouse = None;
                st.known = None;
                st.problem = None;
                st.push_log("已忘掉上次的接口，重新探测".into());
                st.manual_disconnect = false;
                match st.try_connect_now() {
                    Ok(m) => st.attach(m),
                    Err(e) => {
                        st.problem = Some(e);
                        st.emit_snapshot();
                    }
                }
            }
            WorkerCmd::Disconnect => {
                st.mouse = None;
                st.problem = None;
                st.manual_disconnect = true;
                st.snap.manual_disconnect = true;
                st.emit_snapshot();
                st.notice("已断开，不会再自动重连", true);
            }
            WorkerCmd::Write(w) => {
                if st.mouse.is_none() {
                    st.notice("鼠标没连上", false);
                    st.emit_snapshot();
                    continue;
                }
                match do_write(&mut st, w) {
                    Ok(msg) => {
                        st.push_log(msg.clone());
                        st.notice(msg, true);
                    }
                    Err(e) => {
                        st.push_log(format!("写入失败：{}", e));
                        st.notice(e, false);
                    }
                }
                if st.mouse.is_some() {
                    st.read_all();
                } else {
                    st.emit_snapshot();
                }
            }
            WorkerCmd::Experimental(ex) => {
                if st.mouse.is_none() {
                    st.notice("鼠标没连上", false);
                    st.emit_snapshot();
                    continue;
                }
                match do_experimental(&mut st, ex) {
                    Ok(msg) => {
                        st.push_log(msg.clone());
                        st.notice(msg, true);
                    }
                    Err(e) => {
                        st.push_log(format!("实验性写入失败：{}", e));
                        st.notice(format!("实验性写入失败：{}", e), false);
                    }
                }
                if st.mouse.is_some() {
                    st.read_all();
                } else {
                    st.emit_snapshot();
                }
            }
        }
    }
}

fn do_write(st: &mut State, w: WriteCmd) -> Result<String, String> {
    match w {
        WriteCmd::SetDpi { x, y, stage } => {
            let sensor_id = st.snap.sensor.id;
            st.with_mouse(|tg| {
                let pf = proto::active_profile(tg)?;
                proto::set_dpi(tg, pf, sensor_id, stage, &x, &y)?;
                let pf = proto::active_profile(tg)?;
                let back = proto::dpi_cfg(tg, pf, sensor_id)?;
                // 期望值：按固件的 5 档补齐规则
                let want = proto::dpi_write_payload(sensor_id, stage, &x, &y);
                let mut want_x = Vec::new();
                let mut want_y = Vec::new();
                for t in 0..5 {
                    let o = 4 + 4 * t;
                    want_x.push(u16::from_be_bytes([want[o], want[o + 1]]));
                    want_y.push(u16::from_be_bytes([want[o + 2], want[o + 3]]));
                }
                let got_x: Vec<u16> = back.x.iter().copied().take(5).collect();
                let got_y: Vec<u16> = back.y.iter().copied().take(5).collect();
                if back.stage as u8 != stage || got_x != want_x || got_y != want_y {
                    return Err(format!(
                        "DPI 没写进去：写了第 {} 档 {:?}/{:?}，读回第 {} 档 {:?}/{:?}",
                        stage, want_x, want_y, back.stage, got_x, got_y
                    ));
                }
                Ok(())
            })?;
            Ok("DPI 已写入（回读一致）".into())
        }
        WriteCmd::SetRate { usb, rate } => {
            st.with_mouse(|tg| {
                proto::set_polling(tg, usb, rate)?;
                let back = proto::polling(tg)?;
                if back.usb != usb || back.rate != rate {
                    return Err(format!(
                        "回报率没写进去：写了 usb {} / 码 {}，读回 usb {} / 码 {}",
                        usb, rate, back.usb, back.rate
                    ));
                }
                Ok(())
            })?;
            Ok("回报率已写入（回读一致）".into())
        }
        WriteCmd::SetButton { btn, code, data } => {
            st.with_mouse(|tg| {
                proto::set_button_assign(tg, btn, code, &data)?;
                let back = proto::read_button_settled(tg, btn)?;
                let same = back.code == code
                    && back.data.len() >= data.len()
                    && back.data.iter().zip(data.iter()).all(|(a, b)| a == b);
                if !same {
                    return Err(format!(
                        "按键 {} 没改成功：写功能 {} {:?}，读回功能 {} {:?}",
                        btn, code, data, back.code, back.data
                    ));
                }
                Ok(())
            })?;
            Ok(format!("按键 {} 已改（回读一致）", btn))
        }
        WriteCmd::SetLedEffect { region, effect, flag, speed, colors } => {
            let ef = LedEffect { effect, flag, speed, colors };
            st.with_mouse(|tg| {
                let pf = proto::active_profile(tg)?;
                proto::set_led_effect(tg, pf, region, &ef)?;
                let back = proto::led_effect(tg, pf, region)?;
                if back != ef {
                    return Err(format!("灯区 {} 灯效没写进去：读回 {:?}", region, back));
                }
                Ok(())
            })?;
            Ok("灯效已写入（回读一致）".into())
        }
        WriteCmd::SetLedBright { region, bright } => {
            st.with_mouse(|tg| {
                let pf = proto::active_profile(tg)?;
                proto::set_led_bright(tg, pf, region, bright)?;
                let back = proto::led_bright(tg, pf, region)?;
                if back != bright {
                    return Err(format!("灯区 {} 亮度没写进去：写 {}，读回 {}", region, bright, back));
                }
                Ok(())
            })?;
            Ok("亮度已写入（回读一致）".into())
        }
        WriteCmd::SetLcdLang { lang } => {
            st.with_mouse(|tg| {
                proto::set_lcd_lang(tg, lang)?;
                let back = proto::lcd_lang(tg)?;
                if back != lang {
                    return Err(format!("屏幕语言没写进去：写 {}，读回 {}", lang, back));
                }
                Ok(())
            })?;
            Ok("屏幕语言已写入（回读一致）".into())
        }
        WriteCmd::SetLcdBright { bright } => {
            st.with_mouse(|tg| {
                proto::set_lcd_bright(tg, bright)?;
                let back = proto::lcd_bright(tg)?;
                if back != bright {
                    return Err(format!("屏幕亮度没写进去：写 {}，读回 {}", bright, back));
                }
                Ok(())
            })?;
            Ok("屏幕亮度已写入（回读一致）".into())
        }
        WriteCmd::SetProfile { id } => {
            st.with_mouse(|tg| {
                proto::set_active_profile(tg, id)?;
                let back = proto::active_profile(tg)?;
                if back != id {
                    return Err(format!("配置没切过去：写 {} 读回 {}", id, back));
                }
                Ok(())
            })?;
            Ok("已切换配置档（回读一致）".into())
        }
        WriteCmd::FactoryReset => {
            st.with_mouse(|tg| proto::factory_reset(tg))?;
            st.push_log("已下发恢复出厂，鼠标要重启一下（约 2 秒）".into());
            std::thread::sleep(Duration::from_millis(1500));
            st.mouse = None;
            Ok("已下发恢复出厂，鼠标重启后会自动重连".into())
        }
    }
}

fn do_experimental(st: &mut State, ex: ExperimentalCmd) -> Result<String, String> {
    match ex {
        ExperimentalCmd::WriteMacro { id, name, steps } => {
            let data = experiment::encode_macro(&steps);
            if data.is_empty() {
                return Err("宏没有内容".into());
            }
            // 保护：先读旧数据（读不到就当空），写失败/读回不一致时尝试恢复
            let old_data = st.with_mouse(|tg| proto::macro_data(tg, id)).ok();
            let old_name = st
                .with_mouse(|tg| proto::macro_name(tg, id))
                .ok()
                .filter(|s| !s.is_empty());
            let res = st.with_mouse(|tg| experiment::write_macro_verified(tg, id, &name, &data));
            if let Err(e) = res {
                // 尝试回滚
                if let (Some(od), Some(on)) = (old_data, old_name) {
                    let _ = st.with_mouse(|tg| experiment::write_macro_verified(tg, id, &on, &od));
                } else {
                    let _ = st.with_mouse(|tg| experiment::delete_macro_verified(tg, id));
                }
                return Err(format!("宏写入失败（已尝试回滚）：{}", e));
            }
            Ok(format!("宏 {} 已写入并读回一致（{} 字节）", id, data.len()))
        }
        ExperimentalCmd::WriteMacroRaw { id, name, data } => {
            if data.is_empty() {
                return Err("宏没有内容".into());
            }
            let old_data = st.with_mouse(|tg| proto::macro_data(tg, id)).ok();
            let old_name = st.with_mouse(|tg| proto::macro_name(tg, id)).ok().filter(|s| !s.is_empty());
            if let Err(e) = st.with_mouse(|tg| experiment::write_macro_verified(tg, id, &name, &data)) {
                if let (Some(od), Some(on)) = (old_data, old_name) {
                    let _ = st.with_mouse(|tg| experiment::write_macro_verified(tg, id, &on, &od));
                } else {
                    let _ = st.with_mouse(|tg| experiment::delete_macro_verified(tg, id));
                }
                return Err(format!("宏写入失败（已尝试回滚）：{}", e));
            }
            Ok(format!("宏 {} 已写入并读回一致（{} 字节）", id, data.len()))
        }
        ExperimentalCmd::DeleteMacro { id } => {
            st.with_mouse(|tg| experiment::delete_macro_verified(tg, id))?;
            Ok(format!("宏 {} 已删除", id))
        }
        ExperimentalCmd::SetLcdBright { bright } => do_write(st, WriteCmd::SetLcdBright { bright }),
    }
}
