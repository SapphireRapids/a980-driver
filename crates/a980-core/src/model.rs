//! 状态快照模型。字段名扁平，serde JSON 直接给界面用。

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Sensor {
    pub id: u8,
    pub model: u8,
    pub max: u16,
    pub step: u16,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Dpi {
    /// 可用档位数（真机 5）
    pub count: usize,
    /// 当前档，从 1 开始
    pub stage: usize,
    pub x: Vec<u16>,
    pub y: Vec<u16>,
}

impl Dpi {
    /// 第 1 开始档位对应的 (x, y)
    pub fn stage_xy(&self, stage: usize) -> Option<(u16, u16)> {
        if stage == 0 || stage > self.x.len().min(self.y.len()) {
            None
        } else {
            Some((self.x[stage - 1], self.y[stage - 1]))
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Polling {
    pub usb: u8,
    pub rate: u8,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Button {
    pub id: u8,
    /// 功能码
    pub code: u8,
    /// 功能参数
    pub data: Vec<u8>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct LedEffect {
    pub effect: u8,
    pub flag: u8,
    pub speed: u8,
    pub colors: Vec<[u8; 3]>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Led {
    pub id: u8,
    pub kind: u8,
    pub fps: u8,
    /// 这个灯区支持的灯效编号
    pub effects: Vec<u8>,
    pub bright: u8,
    pub effect: LedEffect,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Macro {
    pub id: u8,
    pub name: String,
    pub size: usize,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Snapshot {
    pub connected: bool,
    pub busy: bool,
    /// 设备的 USB PID（0x1045 为本机实测的 A980；其它为 A980 系列白名单 PID）
    pub pid: u16,
    /// 正在用的接口路径（诊断用）
    pub interface: String,
    pub fw: String,
    pub hw: String,
    pub sn: String,
    pub sensor: Sensor,
    pub dpi: Dpi,
    pub rate: Polling,
    pub buttons: Vec<Button>,
    pub leds: Vec<Led>,
    pub macros: Vec<Macro>,
    pub profiles: Vec<u8>,
    pub profile_active: u8,
    pub lcd_lang: Option<u8>,
    pub lcd_bright: Option<u8>,
    pub battery: Option<u8>,
    /// 最近一次失败的说明，null 表示一切正常
    pub problem: Option<String>,
    /// 探测/收发日志，最新在最后
    pub log: Vec<String>,
    /// 用户手动断开后，不要再自动重连，等用户点“连接”
    pub manual_disconnect: bool,
    /// 这个 PID 是否在本机实测过（0x1045 是；其它 A980 系列白名单 PID 只是枚举允许）
    pub verified_model: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_roundtrip() {
        let s = Snapshot {
            connected: true,
            fw: "1.2.1".into(),
            dpi: Dpi { count: 5, stage: 3, x: vec![400, 800, 1600, 3200, 6400], y: vec![400, 800, 1600, 3200, 6400] },
            ..Default::default()
        };
        let j = serde_json::to_string(&s).unwrap();
        let back: Snapshot = serde_json::from_str(&j).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn dpi_stage_xy_is_one_based() {
        let d = Dpi { count: 2, stage: 1, x: vec![400, 800], y: vec![400, 800] };
        assert_eq!(d.stage_xy(1), Some((400, 400)));
        assert_eq!(d.stage_xy(2), Some((800, 800)));
        assert_eq!(d.stage_xy(0), None);
        assert_eq!(d.stage_xy(3), None);
    }
}
