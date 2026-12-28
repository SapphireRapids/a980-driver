//! CPUI 状态模型：App::ui 每帧读取这里，事件通过 worker 线程异步写回。

use cpui::t;
use a980_core::experiment::MacroStep;
use a980_core::hid;
use a980_core::model::{LedEffect, Snapshot};
use cpui::{App, AppControl, Ui, Waker};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender};

use crate::settings::Settings;
use crate::worker::{self, ExperimentalCmd, WorkerCmd, WorkerEvent, WriteCmd};

/// 需要重绘 / 弹 toast 的待处理提示
pub struct ToastMsg {
    pub text: String,
    pub ok: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Overview,
    Performance,
    Buttons,
    Macros,
    Lighting,
    Screen,
    Profiles,
    Settings,
    Diagnostics,
}

/// 宏编辑器草稿
#[derive(Clone)]
pub struct MacroDraft {
    /// 0 表示新建
    pub id: u8,
    pub name: String,
    pub steps: Vec<MacroStep>,
    pub dirty: bool,
    pub is_new: bool,
    /// 该宏当前在鼠标里的原始数据（写回失败回滚靠 worker 自己读，这里只做显示）
    pub loaded: bool,
}

impl Default for MacroDraft {
    fn default() -> Self {
        MacroDraft { id: 1, name: String::new(), steps: Vec::new(), dirty: false, is_new: true, loaded: false }
    }
}

/// 按键页的草稿：每个按键一个选择 key
#[derive(Clone)]
pub struct ButtonDraft {
    pub id: u8,
    pub key: Option<String>, // None = 当前是固件专有、只读
    pub selected: String,    // 下拉框选中的 key
}

#[derive(Clone)]
pub struct LightingDraft {
    pub zone: u8,
    pub effect: u8,
    pub flag: u8,
    pub speed: u8,
    pub bright: u8,
    pub colors: Vec<[u8; 3]>,
    pub initialized: bool,
}

impl Default for LightingDraft {
    fn default() -> Self {
        LightingDraft { zone: 0, effect: 1, flag: 0, speed: 2, bright: 255, colors: Vec::new(), initialized: false }
    }
}

pub struct ScreenState {
    pub image_path: Option<String>,
    pub image_size: Option<(u32, u32)>,
    pub fit: u8, // 0 contain, 1 cover
    pub preview: Option<cpui::Bitmap>,
}

pub struct UiState {
    pub snap: Snapshot,
    pub page: Page,
    pub settings: Settings,
    pub lang_tag: &'static str,
    /// mock 模式（离屏渲染 / 演示）：不连设备、不发写命令
    pub mock: bool,

    /// 第一次 ui() 时拿到的 waker，交给 worker
    waker_sent: bool,
    pub waker: Option<Waker>,

    // ---- 写请求通道 ----
    cmd_tx: Option<Sender<WorkerCmd>>,
    evt_rx: Option<Receiver<WorkerEvent>>,

    // ---- 页面草稿 ----
    pub dpi_draft: Option<(Vec<u16>, Vec<u16>, usize)>, // (x, y, stage)
    pub dpi_link: bool,
    pub dpi_dirty: bool,
    /// DPI 写入已发出，等 worker 的结果通知（成功后按回读重建草稿；失败保留草稿）
    pub dpi_pending_write: bool,
    pub buttons_draft: Vec<ButtonDraft>,
    pub buttons_from_snap: bool,
    pub macro_draft: MacroDraft,
    pub macro_selected: Option<u8>,
    pub lighting: LightingDraft,
    pub screen_state: ScreenState,
    pub pending_profile: Option<u8>,
    pub pending_factory: bool,
    pub pending_experimental: bool,
    pub pending_lcd_bright: bool,

    // ---- 提示 ----
    pub toasts: VecDeque<ToastMsg>,

    // ---- 托盘/系统 ----
    pub tray: Option<cpui_desktop::Tray>,
    pub tray_tried: bool,
    pub tray_menu_dirty: bool,
    pub notify: Option<cpui_notify::Notifications>,
    pub last_connected: bool,
    pub exiting: bool,
    /// 点 X 时弹「关闭提示」对话框（下一帧 ui() 里打开）
    pub close_prompt: bool,
    /// 关闭提示里「记住我的选择」勾选状态
    pub close_remember: bool,
    /// 窗口被隐藏到托盘（下次从托盘打开时重新可见）
    pub hidden_to_tray: bool,
    /// 本帧请求隐藏主窗口（在 ui() / update 里执行，因为 close_requested 拿不到 Ui/AppControl）
    pub hide_requested: bool,
    /// 以 --tray 启动（无主窗口，只驻留托盘）
    pub started_in_tray: bool,

    // ---- 诊断 ----
    pub busy_writes: usize,
    pub last_apply_note: Option<String>,

    /// 单实例守卫（进程存活期间一直持有）
    pub single: Option<cpui_desktop::SingleInstance>,
}

impl UiState {
    pub fn new(settings: Settings, worker: worker::WorkerHandle) -> Self {
        let lang_tag = settings.effective_language();
        UiState {
            snap: Snapshot::default(),
            page: Page::Overview,
            settings,
            lang_tag,
            waker_sent: false,
            waker: None,
            cmd_tx: Some(worker.tx),
            evt_rx: Some(worker.rx),
            dpi_draft: None,
            dpi_link: true,
            dpi_dirty: false,
            dpi_pending_write: false,
            buttons_draft: Vec::new(),
            buttons_from_snap: false,
            macro_draft: MacroDraft::default(),
            macro_selected: None,
            lighting: LightingDraft::default(),
            screen_state: ScreenState { image_path: None, image_size: None, fit: 0, preview: None },
            pending_profile: None,
            pending_factory: false,
            pending_experimental: false,
            pending_lcd_bright: false,
            toasts: VecDeque::new(),
            tray: None,
            tray_tried: false,
            tray_menu_dirty: false,
            notify: None,
            last_connected: false,
            exiting: false,
            close_prompt: false,
            close_remember: true,
            busy_writes: 0,
            last_apply_note: None,
            single: None,
            hidden_to_tray: false,
            hide_requested: false,
            started_in_tray: false,
            mock: false,
        }
    }

    pub fn send(&self, cmd: WorkerCmd) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(cmd);
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, ok: bool) {
        self.toasts.push_back(ToastMsg { text: text.into(), ok });
        if self.toasts.len() > 8 {
            self.toasts.pop_front();
        }
    }

    pub fn refresh(&mut self) {
        self.send(WorkerCmd::Refresh);
    }

    pub fn toggle_connect(&mut self) {
        if self.snap.connected {
            self.send(WorkerCmd::Disconnect);
        } else {
            self.send(WorkerCmd::Connect);
        }
    }

    pub fn write(&mut self, w: WriteCmd) {
        self.busy_writes += 1;
        self.send(WorkerCmd::Write(w));
    }

    pub fn experimental(&mut self, ex: ExperimentalCmd) {
        self.busy_writes += 1;
        self.send(WorkerCmd::Experimental(ex));
    }

    /// 把 worker 发来的事件吸收进状态（在每帧开头调用）
    pub fn drain_worker(&mut self, ui: &mut Ui<'_>) {
        if !self.waker_sent {
            self.waker_sent = true;
            let w = ui.waker();
            self.waker = Some(w.clone());
            if let Some(tx) = &self.cmd_tx {
                worker::send_waker(tx, w.clone());
            }
        }
        let mut events = Vec::new();
        if let Some(rx) = &self.evt_rx {
            while let Ok(e) = rx.try_recv() {
                events.push(e);
            }
        }
        for e in events {
            match e {
                WorkerEvent::Snapshot(s) => {
                    let was = self.last_connected;
                    self.snap = s;
                    let now = self.snap.connected;
                    if now != was {
                        self.last_connected = now;
                        // 状态变化后刷新页内草稿
                        self.on_connection_changed(ui);
                        self.notify_connection(now);
                        self.tray_menu_dirty = true;
                    }
                }
                WorkerEvent::MacroData { id, data } => {
                    if st_macro_matches(&self.macro_draft, id) {
                        let steps = a980_core::experiment::decode_macro(&data);
                        self.macro_draft.steps = steps;
                        self.macro_draft.id = id;
                        self.macro_draft.loaded = true;
                        self.macro_draft.dirty = false;
                        self.toast(t!("macro-loaded", n = data.len()).to_string(), true);
                    }
                }
                WorkerEvent::Notice { text, ok } => {
                    if !ok || self.busy_writes > 0 {
                        self.busy_writes = self.busy_writes.saturating_sub(1);
                    }
                    if self.dpi_pending_write {
                        self.dpi_pending_write = false;
                        if ok {
                            // 写入成功：草稿作废，下一帧按设备回读重建
                            self.dpi_draft = None;
                            self.dpi_dirty = false;
                        }
                        // 失败则保留草稿，方便用户重试
                    }
                    self.toast(text, ok);
                }
            }
        }
        // toast 弹出
        while let Some(t) = self.toasts.pop_front() {
            if t.ok {
                ui.toast(t.text).success();
            } else {
                ui.toast(t.text).danger();
            }
        }
    }

    fn on_connection_changed(&mut self, _ui: &mut Ui<'_>) {
        // 清空各类草稿，让页面按新快照重建
        self.dpi_draft = None;
        self.dpi_dirty = false;
        self.buttons_from_snap = false;
        self.buttons_draft.clear();
        self.lighting = LightingDraft::default();
        self.macro_draft = MacroDraft::default();
        self.macro_selected = None;
    }

    fn notify_connection(&mut self, connected: bool) {
        if !self.settings.notifications {
            return;
        }
        let Some(n) = &self.notify else { return };
        let zh = self.lang_tag.starts_with("zh");
        let (title, body) = if zh {
            ("A980 驱动中心", if connected { "鼠标已连接" } else { "鼠标已断开" })
        } else {
            ("A980 Driver Center", if connected { "Mouse connected" } else { "Mouse disconnected" })
        };
        let _ = n.send("conn", cpui_notify::Notification::new(title).body(body));
    }

    /// 立即应用语言 / 外观变更
    pub fn apply_pending_ui(&mut self, ui: &mut Ui<'_>) {
        let want_lang = self.settings.effective_language();
        if want_lang != self.lang_tag {
            self.lang_tag = want_lang;
            ui.set_language(want_lang);
            ui.set_title(t!("app-name"));
            self.tray_menu_dirty = true;
        } else if cpui::i18n::language().is_none() {
            ui.set_language(want_lang);
        }
        let app = match self.settings.appearance.as_str() {
            "light" => cpui::Appearance::Light,
            "dark" => cpui::Appearance::Dark,
            _ => cpui::Appearance::System,
        };
        ui.set_appearance(app);
    }

    pub fn save_settings(&mut self) {
        if let Err(e) = self.settings.save() {
            self.toast(format!("设置保存失败：{}", e), false);
        }
    }

    /// 构造初始窗口 Options
    /// 离屏渲染 / 演示用的假状态（不连设备）
    pub fn mock_for_render(lang: &'static str, dark: bool) -> Self {
        let mock = mock_snapshot();
        let mut st = UiState {
            snap: mock,
            page: Page::Overview,
            settings: Settings { language: lang.to_string(), appearance: if dark { "dark".into() } else { "light".into() }, allow_experimental: true, ..Default::default() },
            lang_tag: lang,
            mock: true,
            waker_sent: true,
            waker: None,
            cmd_tx: None,
            evt_rx: None,
            dpi_draft: None,
            dpi_link: true,
            dpi_dirty: false,
            dpi_pending_write: false,
            buttons_draft: Vec::new(),
            buttons_from_snap: false,
            macro_draft: MacroDraft::default(),
            macro_selected: None,
            lighting: LightingDraft::default(),
            screen_state: ScreenState { image_path: None, image_size: None, fit: 0, preview: None },
            pending_profile: None,
            pending_factory: false,
            pending_experimental: false,
            pending_lcd_bright: false,
            toasts: VecDeque::new(),
            tray: None,
            tray_tried: true,
            tray_menu_dirty: false,
            notify: None,
            last_connected: true,
            exiting: false,
            close_prompt: false,
            close_remember: true,
            busy_writes: 0,
            last_apply_note: None,
            single: None,
            hidden_to_tray: false,
            hide_requested: false,
            started_in_tray: false,
        };
        st.macro_draft = MacroDraft {
            id: 1,
            name: "Macro 1".into(),
            steps: vec![
                MacroStep::Key { usage: 0x04, down: true },
                MacroStep::Delay { ms: 50 },
                MacroStep::Key { usage: 0x04, down: false },
                MacroStep::Mouse { btn: 1, down: true },
                MacroStep::Mouse { btn: 1, down: false },
            ],
            dirty: true,
            is_new: false,
            loaded: true,
        };
        st.macro_selected = Some(1);
        st
    }

    /// 按当前设置构造窗口 Options（从托盘重新打开窗口时用，保证外观/语言跟随设置）
    pub fn options_with(&self) -> cpui::Options {
        let light = cpui::Theme::light().with_accent(cpui::Color::hex(0x2563eb)).with_base_color(cpui::BaseColor::Zinc);
        let dark = cpui::Theme::dark().with_accent(cpui::Color::hex(0x3b82f6)).with_base_color(cpui::BaseColor::Zinc);
        let lang = self.settings.effective_language();
        let locale = if lang == "zh-CN" { cpui::Locale::zh_cn() } else { cpui::Locale::en() };
        cpui::Options::new(t!("app-name").to_string())
            .size(1040, 700)
            .min_size(820, 560)
            .themes(light, dark)
            .appearance(match self.settings.appearance.as_str() {
                "light" => cpui::Appearance::Light,
                "dark" => cpui::Appearance::Dark,
                _ => cpui::Appearance::System,
            })
            .locale(locale)
            .icon(crate::assets::app_icon())
            .app_id("Dareu.A980.Driver")
    }

    pub fn options() -> cpui::Options {
        let settings = Settings::load();
        let light = cpui::Theme::light().with_accent(cpui::Color::hex(0x2563eb)).with_base_color(cpui::BaseColor::Zinc);
        let dark = cpui::Theme::dark().with_accent(cpui::Color::hex(0x3b82f6)).with_base_color(cpui::BaseColor::Zinc);
        let lang = settings.effective_language();
        let locale = if lang == "zh-CN" { cpui::Locale::zh_cn() } else { cpui::Locale::en() };
        cpui::Options::new(t!("app-name").to_string())
            .size(1040, 700)
            .min_size(820, 560)
            .themes(light, dark)
            .appearance(match settings.appearance.as_str() {
                "light" => cpui::Appearance::Light,
                "dark" => cpui::Appearance::Dark,
                _ => cpui::Appearance::System,
            })
            .locale(locale)
            .icon(crate::assets::app_icon())
            .app_id("Dareu.A980.Driver")
    }
}

impl App for UiState {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        crate::pages::draw(ui, self);
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        // --tray 启动时没有窗口、ui() 不会运行：在 update 里先把 waker 交给 worker，
        // 这样 worker 的事件也能唤醒托盘驻留进程
        if !self.waker_sent {
            self.waker_sent = true;
            let w = app.waker();
            self.waker = Some(w.clone());
            if let Some(tx) = &self.cmd_tx {
                worker::send_waker(tx, w);
            }
        }
        if self.hide_requested {
            self.hide_requested = false;
            app.hide_window(cpui::Window::MAIN);
        }
        // 没有托盘且窗口被隐藏 → 直接退出，避免僵尸进程
        if self.hidden_to_tray && self.tray.is_none() {
            self.exiting = true;
            app.quit();
            return;
        }
        // 托盘：第一次 update 时创建（主线程）
        if !self.tray_tried {
            self.tray_tried = true;
            match cpui_desktop::Tray::new("Dareu.A980.Driver", &crate::assets::tray_icon()) {
                Ok(tray) => {
                    tray.wake_with(app.waker());
                    tray.set_tooltip("A980 驱动中心");
                    tray.set_menu(&self.build_tray_menu());
                    self.tray = Some(tray);
                }
                Err(_) => {
                    // 没有托盘可用：关闭窗口就退出
                }
            }
            if self.notify.is_none() {
                self.notify = cpui_notify::Notifications::new("A980 驱动中心", app.waker()).ok();
            }
        }
        if self.tray_menu_dirty {
            self.tray_menu_dirty = false;
            if let Some(t) = &self.tray {
                t.set_menu(&self.build_tray_menu());
            }
        }
        // 托盘事件
        let events: Vec<_> = self.tray.iter().flat_map(|t| t.events()).collect();
        for ev in events {
            match ev {
                cpui_desktop::TrayEvent::Clicked => {
                    self.open_main(app);
                }
                cpui_desktop::TrayEvent::Menu(id) => match id.as_str() {
                    "open" => {
                        self.open_main(app);
                    }
                    "reconnect" => {
                        let _ = self.cmd_tx.as_ref().map(|tx| tx.send(WorkerCmd::Reconnect));
                    }
                    "quit" => {
                        self.exiting = true;
                        app.quit();
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        // 第二个实例被转发过来：打开主窗口
        if let Some(inst) = &self.single {
            for _act in inst.activations() {
                self.open_main(app);
            }
        }
        // 所有窗口都关了：退出（托盘驻留模式除外）
        if app.windows().is_empty() && !self.started_in_tray && !self.hidden_to_tray {
            self.exiting = true;
            app.quit();
        }
    }

    fn close_requested(&mut self, window: cpui::Window) -> bool {
        use crate::settings::{decide, CloseDecision};
        // 非主窗口直接关
        if window != cpui::Window::MAIN {
            return true;
        }
        match decide(self.settings.close_action(), self.tray.is_some(), self.exiting) {
            CloseDecision::Close => {
                self.exiting = true;
                true
            }
            CloseDecision::HideToTray => {
                self.hidden_to_tray = true;
                self.hide_requested = true;
                false
            }
            CloseDecision::ShowPrompt => {
                self.close_prompt = true;
                false
            }
        }
    }
}

impl UiState {
    fn build_tray_menu(&self) -> cpui_desktop::TrayMenu {
        let zh = self.lang_tag.starts_with("zh");
        let (open, reconn, quit, status) = if zh {
            ("打开主窗口", "重新连接", "退出", if self.snap.connected { "已连接" } else { "未连接" })
        } else {
            ("Open window", "Reconnect", "Quit", if self.snap.connected { "Connected" } else { "Disconnected" })
        };
        cpui_desktop::TrayMenu::new()
            .item(cpui_desktop::TrayItem::new("status", status).disabled(true))
            .separator()
            .item(cpui_desktop::TrayItem::new("open", open))
            .item(cpui_desktop::TrayItem::new("reconnect", reconn))
            .separator()
            .item(cpui_desktop::TrayItem::new("quit", quit))
    }
}

/// 根据当前灯区状态初始化/重置光效草稿
pub fn ensure_lighting_draft(st: &mut UiState) {
    let snap = &st.snap;
    if snap.leds.is_empty() {
        st.lighting.initialized = false;
        return;
    }
    let zone = if snap.leds.iter().any(|l| l.id == st.lighting.zone) {
        st.lighting.zone
    } else {
        snap.leds[0].id
    };
    if !st.lighting.initialized || !snap.leds.iter().any(|l| l.id == st.lighting.zone) {
        if let Some(l) = snap.leds.iter().find(|l| l.id == zone) {
            st.lighting = LightingDraft {
                zone: l.id,
                effect: l.effect.effect,
                flag: l.effect.flag,
                speed: l.effect.speed,
                bright: l.bright,
                colors: l.effect.colors.clone(),
                initialized: true,
            };
        }
    }
}

/// 从快照重建按键草稿
pub fn ensure_buttons_draft(st: &mut UiState) {
    if st.buttons_from_snap && st.buttons_draft.len() == st.snap.buttons.len() {
        // 如果设备端值变了（写入成功后），按新快照刷新
        let same = st.snap.buttons.iter().zip(st.buttons_draft.iter()).all(|(b, d)| {
            b.id == d.id
                && a980_core::tables::choice_key_for(b.code, &b.data, &macro_pairs(&st.snap)).as_deref()
                    == Some(d.selected.as_str())
        });
        if same {
            return;
        }
    }
    let macros = macro_pairs(&st.snap);
    st.buttons_draft = st
        .snap
        .buttons
        .iter()
        .map(|b| {
            let key = a980_core::tables::choice_key_for(b.code, &b.data, &macros);
            ButtonDraft {
                id: b.id,
                key: key.clone(),
                selected: key.unwrap_or_else(|| "custom".to_string()),
            }
        })
        .collect();
    st.buttons_from_snap = true;
}

pub fn macro_pairs(snap: &Snapshot) -> Vec<(u8, String)> {
    snap.macros.iter().map(|m| (m.id, m.name.clone())).collect()
}

/// 让 worker 去做一次带确认的写（供页面调用）
pub fn send_led_apply(st: &mut UiState) {
    let d = &st.lighting;
    st.write(WriteCmd::SetLedEffect {
        region: d.zone,
        effect: d.effect,
        flag: d.flag,
        speed: d.speed,
        colors: d.colors.clone(),
    });
}

/// 取接口目录（诊断页显示用）
pub fn data_dir_text() -> String {
    hid::data_dir().map(|p| p.display().to_string()).unwrap_or_else(|| "%APPDATA%\\a980-driver".into())
}

/// 离屏渲染 / 演示用的假快照（纯展示，不代表设备实时状态）
pub fn mock_snapshot() -> Snapshot {
    use a980_core::model::*;
    Snapshot {
        connected: true,
        busy: false,
        pid: 0x1045,
        interface: "A980 [c/1] mi_03".into(),
        fw: "1.2.1".into(),
        hw: "1.x".into(),
        sn: "".into(),
        sensor: Sensor { id: 1, model: 12, max: 26000, step: 50 },
        dpi: Dpi { count: 5, stage: 4, x: vec![400, 800, 1600, 3200, 6400], y: vec![400, 800, 1600, 3200, 6400] },
        rate: Polling { usb: 1, rate: 8 },
        buttons: vec![
            Button { id: 1, code: 1, data: vec![1, 0, 0, 0, 0] },
            Button { id: 2, code: 1, data: vec![2, 0, 0, 0, 0] },
            Button { id: 3, code: 1, data: vec![3, 0, 0, 0, 0] },
            Button { id: 4, code: 1, data: vec![4, 0, 0, 0, 0] },
            Button { id: 5, code: 1, data: vec![5, 0, 0, 0, 0] },
            Button { id: 10, code: 4, data: vec![1, 0, 0, 0, 0] },
            Button { id: 11, code: 4, data: vec![255, 0, 0, 0, 0] },
            Button { id: 9, code: 16, data: vec![0, 0, 0, 0, 0] },
            Button { id: 8, code: 17, data: vec![0, 0, 0, 0, 0] },
            Button { id: 14, code: 22, data: vec![1, 144, 1, 144, 0] },
            Button { id: 15, code: 30, data: vec![0, 0, 0, 0, 0] },
            Button { id: 16, code: 1, data: vec![5, 0, 0, 0, 0] },
            Button { id: 17, code: 1, data: vec![4, 0, 0, 0, 0] },
            Button { id: 18, code: 6, data: vec![8, 8, 0, 0, 0] },
            Button { id: 19, code: 6, data: vec![8, 7, 0, 0, 0] },
        ],
        leds: vec![Led {
            id: 1,
            kind: 4,
            fps: 33,
            effects: vec![1, 2, 5, 11, 4, 3, 9],
            bright: 255,
            effect: LedEffect { effect: 5, flag: 0, speed: 1, colors: vec![[255, 122, 0], [0, 122, 255]] },
        }],
        macros: vec![Macro { id: 1, name: "Macro 1".into(), size: 36 }],
        profiles: vec![1, 2, 3, 4, 5, 6],
        profile_active: 1,
        lcd_lang: Some(0),
        lcd_bright: None,
        battery: None,
        problem: None,
        log: vec![
            "连上 A980 [c/1]（固件 1.2.1）".into(),
            "灯区 1 灯效读不到：设备返回状态 0x05（c3 m0x82）".into(),
        ],
        manual_disconnect: false,
        verified_model: true,
    }
}

/// 宏草稿是否可写
pub fn macro_ready(st: &UiState) -> bool {
    st.settings.allow_experimental && st.snap.connected && !st.macro_draft.name.trim().is_empty() && !st.macro_draft.steps.is_empty()
}

/// 让编译器知道 LedEffect 被用到（页面重新构造时用）
#[allow(dead_code)]
pub fn _led_effect_ty(_e: &LedEffect) {}

impl UiState {
    /// 从托盘/第二实例唤起主窗口：没有就打开，藏了就聚焦
    fn open_main(&mut self, app: &mut AppControl<'_>) {
        self.hidden_to_tray = false;
        if app.windows().contains(&cpui::Window::MAIN) || app.is_window_visible(cpui::Window::MAIN) {
            app.focus_window(cpui::Window::MAIN);
        } else {
            // 以 --tray 启动时主窗口从未创建（run_in_background），用带标题的 Options 新建
            self.started_in_tray = false;
            let opts = self.options_with();
            app.open_window(cpui::Window::MAIN, opts);
        }
    }
}

/// 宏数据回包是否对应正在编辑的草稿
fn st_macro_matches(draft: &MacroDraft, id: u8) -> bool {
    draft.id == id
}
