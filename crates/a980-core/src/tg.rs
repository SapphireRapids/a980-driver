//! TG 协议层（65 字节 HID Feature Report）。
//!
//! 线缆格式与字段含义逆向自 dr.dareu.com 官方网页驱动，并在真机上逐条实测：
//!
//! ```text
//! [0] 报告 ID（0）  [1] 状态  [2] size  [3] class  [4] cmd  [5] profile  [6] 0  [7..] payload
//! ```
//!
//! 应答镜像这个布局，只是 payload 整体往后错一个字节（从 [7] 开始，[6] 恒为 0）。
//! 状态低 4 位等于 2 代表成功，0xAA 代表还没数据，0x05 代表这条命令固件不支持。

use std::time::Duration;

/// 一个 feature report 的总长度，含开头那个 report ID 字节
pub const REPORT: usize = 65;

/// 请求帧里 payload 的起点
const REQ_PAY: usize = 6;

/// 应答里 payload 的起点（比请求多一个前导 0 字节）
const REPLY_PAY: usize = 7;

/// payload 上限（和官方驱动一致，别顶满）
const PAYLOAD_MAX: usize = 58;

/// 支持枚举的 A980 系列 VID
pub const VID: u16 = 0x260D;

/// 本机实测过的 PID：A980 有线版（TM238，固件 1.2.1）
pub const PID_A980: u16 = 0x1045;

/// A980 系列白名单 PID（只允许枚举连接，其中除 0x1045 外都未在本机实测）
pub const FAMILY_PIDS: &[u16] = &[0x1045, 0x1129, 0x1130, 0x1131, 0x1148];

/// PID 是否属于 A980 系列白名单
pub fn is_family_pid(pid: u16) -> bool {
    FAMILY_PIDS.contains(&pid)
}

pub const CLS_DEV: u8 = 0;
pub const CLS_BTN: u8 = 2;
pub const CLS_LED: u8 = 3;
pub const CLS_SNR: u8 = 4;
pub const CLS_PFL: u8 = 5;
pub const CLS_MCO: u8 = 6;
pub const CLS_PWR: u8 = 7;
pub const CLS_LCD: u8 = 11;

/// GET 位，和 cmd 按位或
pub const GET: u8 = 0x80;

/// 写命令（就是不加位）
pub const SET: u8 = 0x00;

/// 还没数据（过一会儿重读）
pub const STATUS_EMPTY: u8 = 0xAA;

/// 固件不支持这条命令
pub const STATUS_UNSUPPORTED: u8 = 0x05;

/// 参数不对
pub const STATUS_BAD_PARAM: u8 = 0x03;

/// 发送后先等设备准备答复
const WAIT_AFTER_SEND_MS: u64 = 25;
/// 轮询间隔
const POLL_MS: u64 = 12;
/// 最多轮询次数
const MAX_ROUNDS: usize = 20;

/// 一次收发的应答
#[derive(Clone)]
pub struct Reply(pub [u8; REPORT]);

impl Reply {
    /// payload 视作以 [7] 为起点的字节流
    pub fn payload(&self) -> &[u8] {
        &self.0[REPLY_PAY..]
    }

    /// 应答回显的 profile 字节（在帧头，不在 payload 里）
    pub fn profile(&self) -> u8 {
        self.0[5]
    }

    /// 应答的状态字节
    pub fn status(&self) -> u8 {
        self.0[1]
    }

    /// 这条应答是不是"成功"
    pub fn is_ok(&self) -> bool {
        self.status() & 0x0F == 2
    }

    pub fn u8(&self, i: usize) -> u8 {
        self.payload().get(i).copied().unwrap_or(0)
    }

    pub fn u16(&self, i: usize) -> u16 {
        let p = self.payload();
        ((p.get(i).copied().unwrap_or(0) as u16) << 8) | p.get(i + 1).copied().unwrap_or(0) as u16
    }

    pub fn slice(&self, from: usize, to: usize) -> Vec<u8> {
        let p = self.payload();
        let to = to.min(p.len());
        if from >= to {
            return Vec::new();
        }
        p[from..to].to_vec()
    }
}

/// 一条已打开的 tg 链路
pub struct Tg<'a> {
    pub dev: &'a hidapi::HidDevice,
}

impl<'a> Tg<'a> {
    /// 组一个请求帧（纯函数，可单测）
    pub fn frame(cls: u8, cmd: u8, size: u8, profile: u8, payload: &[u8]) -> [u8; REPORT] {
        let mut b = [0u8; REPORT];
        b[2] = size;
        b[3] = cls;
        b[4] = cmd;
        b[5] = profile;
        let n = payload.len().min(PAYLOAD_MAX);
        b[REQ_PAY..REQ_PAY + n].copy_from_slice(&payload[..n]);
        b
    }

    /// 这一帧是不是我们这条命令的应答（类/命令号对得上；echo 前缀也要对得上）
    pub fn matches(buf: &[u8; REPORT], cls: u8, cmd: u8, expect: &[u8]) -> bool {
        if buf[3] != cls || buf[4] != cmd {
            return false;
        }
        if !expect.is_empty() && &buf[REPLY_PAY..REPLY_PAY + expect.len()] != expect {
            return false;
        }
        true
    }

    /// 一问一答（串行）。回帧要认得出是我们这条命令：鼠标一次只留一个答复位，
    /// 串过来的帧直接放过重读，不重发请求，免得 SET 被重复执行。
    pub fn xchg(&self, cls: u8, cmd: u8, size: u8, profile: u8, payload: &[u8]) -> Result<Reply, String> {
        self.xchg_echo(cls, cmd, size, profile, payload, &[])
    }

    /// 同 xchg，但额外要求应答 payload 的前 expect.len() 个字节和 expect 完全一致。
    pub fn xchg_echo(
        &self,
        cls: u8,
        cmd: u8,
        size: u8,
        profile: u8,
        payload: &[u8],
        expect: &[u8],
    ) -> Result<Reply, String> {
        let out = Self::frame(cls, cmd, size, profile, payload);
        if let Err(e) = self.dev.send_feature_report(&out) {
            return Err(format!("发送失败：{}", e));
        }
        std::thread::sleep(Duration::from_millis(WAIT_AFTER_SEND_MS));
        let mut buf = [0u8; REPORT];
        for round in 0..MAX_ROUNDS {
            /* GET 到第 8、15 轮还没认出来就补发一次：鼠标一次只留一个答复位，上一轮
               的残帧还占着位置时它会把新答复整个丢掉。SET 绝不补发——写命令重复执行
               不是幂等的（恢复出厂、切配置这类发两遍就出了两回事）。 */
            if (round == 8 || round == 15) && cmd & GET != 0 {
                let _ = self.dev.send_feature_report(&out);
            }
            buf[0] = 0;
            match self.dev.get_feature_report(&mut buf) {
                Ok(n) if n >= 2 => {
                    let st = buf[1];
                    if buf[3] != cls || buf[4] != cmd {
                        std::thread::sleep(Duration::from_millis(POLL_MS));
                        continue;
                    }
                    if st == STATUS_EMPTY || st == 0x00 {
                        std::thread::sleep(Duration::from_millis(POLL_MS));
                        continue;
                    }
                    if st & 0xF == 2 {
                        if !expect.is_empty()
                            && buf[REPLY_PAY..].len() >= expect.len()
                            && buf[REPLY_PAY..REPLY_PAY + expect.len()] != *expect
                        {
                            std::thread::sleep(Duration::from_millis(POLL_MS));
                            continue;
                        }
                        return Ok(Reply(buf));
                    }
                    return Err(format!("设备返回状态 0x{:02X}（c{} m0x{:02X}）", st, cls, cmd));
                }
                Ok(_) => {
                    std::thread::sleep(Duration::from_millis(POLL_MS));
                }
                Err(e) => {
                    let msg = e.to_string();
                    if is_gone(&msg) {
                        return Err(msg);
                    }
                    std::thread::sleep(Duration::from_millis(POLL_MS));
                }
            }
        }
        Err(format!("设备无应答（c{} m0x{:02X}）", cls, cmd))
    }

    /// 分包读大块数据：先宣告要读多少，再 48 字节一片拉回来。
    ///
    /// 请求 payload 前垫一个 0（与其它写命令同一约定），其后是 `prefix`、总长
    /// （`addr` 字节大端）、偏移（`addr` 字节大端）、数据块；应答 payload 从 byte 7
    /// 起是 `prefix`（不含垫字节）、总长、偏移、数据块。真机实测（固件 1.2.1）：
    /// 少了垫字节，宏名/宏数据读回来全是 0。
    pub fn multi_get(&self, cls: u8, cmd: u8, prefix: &[u8], addr: usize, profile: u8) -> Result<Vec<u8>, String> {
        let plen = prefix.len();
        let mut first = vec![0u8];
        first.extend_from_slice(prefix);
        let r = self.xchg(cls, cmd, 1, profile, &first)?;
        let total = read_addr(r.payload(), plen, addr);
        let mut out = vec![0u8; total];
        let mut got = 0usize;
        while got < total {
            let chunk = (total - got).min(48);
            let mut pl = Vec::with_capacity(1 + plen + 2 * addr + chunk);
            pl.push(0u8);
            pl.extend_from_slice(prefix);
            push_be(&mut pl, total, addr);
            push_be(&mut pl, got, addr);
            pl.extend(std::iter::repeat(0u8).take(chunk));
            let r = self.xchg(cls, cmd, (chunk + plen + 2 * addr) as u8, profile, &pl)?;
            let body = r.slice(plen + 2 * addr, plen + 2 * addr + chunk);
            let n = body.len().min(total - got);
            out[got..got + n].copy_from_slice(&body[..n]);
            got += chunk;
        }
        Ok(out)
    }

    /// 分包写大块数据（与 multi_get 同一布局）：请求 payload = 垫 0 + `prefix` + 总长 +
    /// 偏移 + 至多 48 字节数据。空数据也会发一帧（总长 0）。
    pub fn multi_set(&self, cls: u8, cmd: u8, prefix: &[u8], data: &[u8], addr: usize, profile: u8) -> Result<(), String> {
        let plen = prefix.len();
        let total = data.len();
        let mut got = 0usize;
        loop {
            let chunk = (total - got).min(48);
            let mut pl = Vec::with_capacity(1 + plen + 2 * addr + chunk);
            pl.push(0u8);
            pl.extend_from_slice(prefix);
            push_be(&mut pl, total, addr);
            push_be(&mut pl, got, addr);
            pl.extend_from_slice(&data[got..got + chunk]);
            let size = (plen + 2 * addr + chunk) as u8;
            self.xchg(cls, cmd, size, profile, &pl)?;
            got += chunk;
            if got >= total {
                break;
            }
        }
        Ok(())
    }
}

fn read_addr(p: &[u8], off: usize, addr: usize) -> usize {
    let mut total = 0usize;
    for k in 0..addr {
        total = (total << 8) | p.get(off + k).copied().unwrap_or(0) as usize;
    }
    total
}

fn push_be(out: &mut Vec<u8>, v: usize, bytes: usize) {
    for k in 0..bytes {
        out.push((v >> (8 * (bytes - 1 - k))) as u8);
    }
}

/// 设备被拔掉时 Windows 的错误文案里通常有这些词
pub fn is_gone(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("not connected") || m.contains("disconnected") || m.contains("handle is invalid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_layout() {
        let f = Tg::frame(CLS_LCD, 3 | SET, 2, 0, &[0, 1]);
        assert_eq!(f[0], 0);
        assert_eq!(f[1], 0);
        assert_eq!(f[2], 2);
        assert_eq!(f[3], 11);
        assert_eq!(f[4], 3);
        assert_eq!(f[5], 0);
        assert_eq!(&f[6..8], &[0, 1]);
        assert!(f[8..].iter().all(|b| *b == 0));
    }

    #[test]
    fn frame_truncates_payload_to_limit() {
        let big = vec![0xAAu8; 100];
        let f = Tg::frame(CLS_BTN, 3 | GET, 8, 1, &big);
        assert_eq!(&f[6..64], &[0xAAu8; 58][..]);
    }

    #[test]
    fn reply_accessors_use_offset_seven() {
        let mut b = [0u8; REPORT];
        b[1] = 0x02;
        b[3] = CLS_DEV;
        b[4] = 0x80;
        b[7] = 1;
        b[8] = 2;
        b[9] = 1;
        b[5] = 3;
        let r = Reply(b);
        assert!(r.is_ok());
        assert_eq!(r.profile(), 3);
        assert_eq!(r.u8(0), 1);
        assert_eq!(r.u8(1), 2);
        assert_eq!(r.u16(1), 0x0201);
        assert_eq!(r.slice(0, 3), vec![1, 2, 1]);
        assert_eq!(r.u8(60), 0);
    }

    #[test]
    fn success_status_rule() {
        let mut b = [0u8; REPORT];
        for st in [0x02u8, 0x12, 0x22, 0xF2] {
            b[1] = st;
            assert!(Reply(b).is_ok(), "status {st:#x} should be ok");
        }
        for st in [0x03u8, 0x05, 0xAA, 0x00, 0x01] {
            b[1] = st;
            assert!(!Reply(b).is_ok(), "status {st:#x} should not be ok");
        }
    }

    #[test]
    fn matches_requires_class_cmd_and_echo() {
        let mut b = [0u8; REPORT];
        b[3] = CLS_BTN;
        b[4] = 3 | GET;
        b[7] = 5; // 键号回显
        assert!(Tg::matches(&b, CLS_BTN, 3 | GET, &[5]));
        assert!(!Tg::matches(&b, CLS_BTN, 3 | GET, &[6]));
        assert!(!Tg::matches(&b, CLS_LED, 3 | GET, &[]));
        assert!(Tg::matches(&b, CLS_BTN, 3 | GET, &[]));
    }

    #[test]
    fn family_pid_whitelist() {
        assert!(is_family_pid(0x1045));
        assert!(is_family_pid(0x1129));
        assert!(!is_family_pid(0x1117)); // A950，不在 A980 系列
        assert!(!is_family_pid(0x024F));
    }

    #[test]
    fn addr_helpers_are_big_endian() {
        let mut v = Vec::new();
        push_be(&mut v, 0x1234, 2);
        assert_eq!(v, vec![0x12, 0x34]);
        assert_eq!(read_addr(&[0x00, 0x00, 0x12, 0x34], 2, 2), 0x1234);
        let mut v3 = Vec::new();
        push_be(&mut v3, 0x010203, 3);
        assert_eq!(v3, vec![1, 2, 3]);
        assert_eq!(read_addr(&[9, 9, 1, 2, 3], 2, 3), 0x010203);
    }
}
