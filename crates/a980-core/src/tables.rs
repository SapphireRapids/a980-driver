//! 常量表：回报率、按键功能码、灯效编号、多媒体键、宏事件类型。
//!
//! 数值来源：官方网页驱动 `dr.dareu.com` 的 `tgdevice.js` / `mouse.js` / `enumeration.js`
//! 与 a980-console 真机读数。

use serde::{Deserialize, Serialize};

/// 回报率档位：器件码 ↔ Hz（真机回报率码 8 = 1000 Hz）
pub const RATES: &[(u8, u16)] = &[
    (64, 125),
    (32, 250),
    (16, 500),
    (8, 1000),
    (4, 2000),
    (2, 4000),
    (1, 8000),
];

pub fn rate_hz(code: u8) -> Option<u16> {
    RATES.iter().find(|(c, _)| *c == code).map(|(_, hz)| *hz)
}

pub fn rate_code(hz: u16) -> Option<u8> {
    RATES.iter().find(|(_, h)| *h == hz).map(|(c, _)| *c)
}

/// 默认灯效列表（设备没上报 effects 时兜底）
pub const DEFAULT_EFFECTS: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 9, 11, 12, 19, 20, 29, 31];

/// 灯效编号 → 中文名（官方驱动里的编号；13–18 被固件过滤掉不用）
pub fn effect_name_zh(id: u8) -> Option<&'static str> {
    Some(match id {
        0 => "关闭",
        1 => "常亮",
        2 => "呼吸",
        3 => "霓虹",
        4 => "激击",
        5 => "波浪",
        6 => "雨滴",
        7 => "聚集",
        8 => "涟漪",
        9 => "跑马灯",
        10 => "旋转",
        11 => "星空",
        12 => "升温",
        19 => "圈速",
        20 => "彩虹",
        21 => "光波",
        22 => "稳流",
        23 => "启动",
        24 => "区域激击",
        25 => "线性激击",
        26 => "瀑布",
        27 => "扫描",
        28 => "心跳",
        29 => "流光",
        30 => "月光呼吸",
        31 => "星光呼吸",
        _ => return None,
    })
}

/// 灯效编号 → 英文名
pub fn effect_name_en(id: u8) -> Option<&'static str> {
    Some(match id {
        0 => "Off",
        1 => "Static",
        2 => "Breathing",
        3 => "Neon",
        4 => "Reactive",
        5 => "Wave",
        6 => "Raindrop",
        7 => "Gather",
        8 => "Ripple",
        9 => "Marquee",
        10 => "Rotate",
        11 => "Starlight",
        12 => "Warmup",
        19 => "Lap",
        20 => "Rainbow",
        21 => "Lightwave",
        22 => "Steady",
        23 => "Startup",
        24 => "Zone Reactive",
        25 => "Linear Reactive",
        26 => "Waterfall",
        27 => "Scan",
        28 => "Heartbeat",
        29 => "Flowing",
        30 => "Moonlight",
        31 => "Starlight Breathing",
        _ => return None,
    })
}

/// 按键编号：1 左 2 右 3 中 4 侧键后 5 侧键前 8 DPI- 9 DPI+ 10 滚轮上 11 滚轮下
/// 14 狙击 15 底部模式键 16..19 额外按键
pub fn button_label_zh(id: u8) -> String {
    match id {
        1 => "左键".into(),
        2 => "右键".into(),
        3 => "中键（滚轮按下）".into(),
        4 => "侧键 · 后".into(),
        5 => "侧键 · 前".into(),
        8 => "DPI － 键".into(),
        9 => "DPI ＋ 键".into(),
        10 => "滚轮上".into(),
        11 => "滚轮下".into(),
        14 => "狙击键".into(),
        15 => "底部模式键".into(),
        other => format!("按键 {}", other),
    }
}

pub fn button_label_en(id: u8) -> String {
    match id {
        1 => "Left".into(),
        2 => "Right".into(),
        3 => "Middle (wheel click)".into(),
        4 => "Side · Back".into(),
        5 => "Side · Forward".into(),
        8 => "DPI −".into(),
        9 => "DPI +".into(),
        10 => "Wheel Up".into(),
        11 => "Wheel Down".into(),
        14 => "Sniper".into(),
        15 => "Bottom mode key".into(),
        other => format!("Button {}", other),
    }
}

/// 多媒体键：USB HID consumer usage（功能码 8，data = [hi, lo, 0,0,0]）
pub const MEDIA_KEYS: &[(u16, &str, &str)] = &[
    (181, "下一曲", "Next track"),
    (182, "上一曲", "Previous track"),
    (183, "停止", "Stop"),
    (205, "播放 / 暂停", "Play / Pause"),
    (226, "静音", "Mute"),
    (233, "音量 +", "Volume +"),
    (234, "音量 −", "Volume −"),
];

pub fn media_name(usage: u16, zh: bool) -> Option<&'static str> {
    MEDIA_KEYS.iter().find(|(u, _, _)| *u == usage).map(|(_, z, e)| if zh { *z } else { *e })
}

/// 按键功能码（官方 `FUNCTION_INDEX` 里 A980 支持的部分）
pub mod func {
    pub const OFF: u8 = 0;
    pub const MOUSE: u8 = 1;
    pub const DOUBLE: u8 = 2;
    pub const WHEEL: u8 = 4;
    pub const MEDIA: u8 = 8;
    pub const MACRO: u8 = 12;
    pub const DPI_UP: u8 = 16;
    pub const DPI_DOWN: u8 = 17;
    pub const DPI_STAGE: u8 = 18;
    pub const SNIPER: u8 = 22;
    pub const LIGHTING_MODE: u8 = 30;
    pub const RESET: u8 = 44;
    pub const WIN_LOCK: u8 = 47;
}

/// 狙击键可选 DPI
pub const SNIPER_DPIS: &[u16] = &[400, 800, 1600, 3200];

/// 鼠标内部按键 id（功能码 1 的 data[0]）
pub const MOUSE_BTN_NAMES: &[(u8, &str, &str)] = &[
    (1, "左键", "Left"),
    (2, "右键", "Right"),
    (3, "中键", "Middle"),
    (4, "侧键后", "Back"),
    (5, "侧键前", "Forward"),
];

/// 一个可分配按键功能（界面下拉用）
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FnChoice {
    pub code: u8,
    pub data: [u8; 5],
    /// 语义化名字（zh / en 由界面合成）
    pub key: String,
}

fn d5(d: &[u8]) -> [u8; 5] {
    let mut o = [0u8; 5];
    for (i, b) in d.iter().take(5).enumerate() {
        o[i] = *b;
    }
    o
}

/// 生成所有可分配功能选项（宏列表参与生成）
pub fn fn_choices(macro_ids: &[(u8, String)]) -> Vec<FnChoice> {
    let mut v = vec![FnChoice { code: func::OFF, data: [0; 5], key: "off".into() }];
    for (id, _, _) in MOUSE_BTN_NAMES {
        v.push(FnChoice { code: func::MOUSE, data: d5(&[*id]), key: format!("mouse:{}", id) });
    }
    v.push(FnChoice { code: func::DOUBLE, data: [0; 5], key: "double".into() });
    v.push(FnChoice { code: func::WHEEL, data: d5(&[1]), key: "wheel:up".into() });
    v.push(FnChoice { code: func::WHEEL, data: d5(&[255]), key: "wheel:down".into() });
    v.push(FnChoice { code: func::DPI_UP, data: [0; 5], key: "dpi_up".into() });
    v.push(FnChoice { code: func::DPI_DOWN, data: [0; 5], key: "dpi_down".into() });
    for n in 1..=5u8 {
        v.push(FnChoice { code: func::DPI_STAGE, data: d5(&[n]), key: format!("stage:{}", n) });
    }
    for d in SNIPER_DPIS {
        let hi = (*d >> 8) as u8;
        let lo = (*d & 0xff) as u8;
        v.push(FnChoice { code: func::SNIPER, data: [hi, lo, hi, lo, 0], key: format!("sniper:{}", d) });
    }
    for (u, _, _) in MEDIA_KEYS {
        v.push(FnChoice {
            code: func::MEDIA,
            data: [(*u >> 8) as u8, (*u & 0xff) as u8, 0, 0, 0],
            key: format!("media:{}", u),
        });
    }
    for (id, name) in macro_ids {
        v.push(FnChoice { code: func::MACRO, data: d5(&[*id]), key: format!("macro:{}:{}", id, name) });
    }
    v.push(FnChoice { code: func::LIGHTING_MODE, data: [0; 5], key: "lighting".into() });
    v.push(FnChoice { code: func::WIN_LOCK, data: [0; 5], key: "win_lock".into() });
    v.push(FnChoice { code: func::RESET, data: [0; 5], key: "reset".into() });
    v
}

/// 某个按键当前赋值（code + 5 字节 data）对应的选项 key
pub fn choice_key_for(code: u8, data: &[u8], macro_ids: &[(u8, String)]) -> Option<String> {
    let mut d = [0u8; 5];
    for (i, b) in data.iter().take(5).enumerate() {
        d[i] = *b;
    }
    let m: Vec<(u8, String)> = macro_ids.to_vec();
    fn_choices(&m)
        .into_iter()
        .find(|c| c.code == code && c.data == d)
        .map(|c| c.key)
}

/// 宏事件类型（官方 MACRO_EVENT_TYPE）
pub mod ev {
    pub const NA: u8 = 0;
    pub const BUTTON: u8 = 1;
    pub const WHEEL: u8 = 2;
    pub const CURSOR: u8 = 3;
    pub const KEY_MAKE: u8 = 4;
    pub const KEY_BREAK: u8 = 5;
    pub const MEDIA_MAKE: u8 = 8;
    pub const MEDIA_BREAK: u8 = 9;
    pub const DELAY_1: u8 = 10;
    pub const DELAY_2: u8 = 11;
    pub const DELAY_3: u8 = 12;
    pub const DELAY_RND: u8 = 13;
    pub const DIGITIZER: u8 = 14;
    pub const END: u8 = 254;
}

/// 常用 HID 键盘 usage（宏编辑器下拉）
pub const KEY_USAGES: &[(u8, &str)] = &[
    (0x04, "A"), (0x05, "B"), (0x06, "C"), (0x07, "D"), (0x08, "E"), (0x09, "F"), (0x0A, "G"),
    (0x0B, "H"), (0x0C, "I"), (0x0D, "J"), (0x0E, "K"), (0x0F, "L"), (0x10, "M"), (0x11, "N"),
    (0x12, "O"), (0x13, "P"), (0x14, "Q"), (0x15, "R"), (0x16, "S"), (0x17, "T"), (0x18, "U"),
    (0x19, "V"), (0x1A, "W"), (0x1B, "X"), (0x1C, "Y"), (0x1D, "Z"),
    (0x1E, "1"), (0x1F, "2"), (0x20, "3"), (0x21, "4"), (0x22, "5"), (0x23, "6"), (0x24, "7"),
    (0x25, "8"), (0x26, "9"), (0x27, "0"),
    (0x28, "Enter"), (0x29, "Esc"), (0x2A, "Backspace"), (0x2B, "Tab"), (0x2C, "Space"),
    (0x2D, "-"), (0x2E, "="), (0x2F, "["), (0x30, "]"), (0x31, "\\"), (0x33, ";"), (0x34, "'"),
    (0x35, "`"), (0x36, ","), (0x37, "."), (0x38, "/"),
    (0x39, "CapsLock"),
    (0x3A, "F1"), (0x3B, "F2"), (0x3C, "F3"), (0x3D, "F4"), (0x3E, "F5"), (0x3F, "F6"),
    (0x40, "F7"), (0x41, "F8"), (0x42, "F9"), (0x43, "F10"), (0x44, "F11"), (0x45, "F12"),
    (0xE0, "Left Ctrl"), (0xE1, "Left Shift"), (0xE2, "Left Alt"), (0xE3, "Left GUI"),
    (0xE4, "Right Ctrl"), (0xE5, "Right Shift"), (0xE6, "Right Alt"), (0xE7, "Right GUI"),
];

pub fn key_usage_name(u: u8) -> Option<&'static str> {
    KEY_USAGES.iter().find(|(k, _)| *k == u).map(|(_, n)| *n)
}

/// 宏鼠标按键掩码 → 名字
pub fn macro_mouse_btn_name(bit: u8, zh: bool) -> String {
    match bit {
        1 => if zh { "左键".into() } else { "Left".into() },
        2 => if zh { "右键".into() } else { "Right".into() },
        4 => if zh { "中键".into() } else { "Middle".into() },
        8 => if zh { "侧键后".into() } else { "Back".into() },
        16 => if zh { "侧键前".into() } else { "Forward".into() },
        _ => format!("#{}", bit),
    }
}

/// 把 DPI 值夹到 [min, max] 并按 step 取整（固件只接受 step 的整数倍）
pub fn clamp_dpi(v: u16, min: u16, max: u16, step: u16) -> u16 {
    let v = v.clamp(min, max);
    let step = step.max(1);
    let mut r = ((v as i32 - min as i32 + step as i32 / 2) / step as i32) * step as i32 + min as i32;
    if r > max as i32 {
        r -= step as i32;
    }
    r.max(min as i32) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_mapping_roundtrip() {
        for (c, hz) in RATES {
            assert_eq!(rate_hz(*c), Some(*hz));
            assert_eq!(rate_code(*hz), Some(*c));
        }
        assert_eq!(rate_code(1000), Some(8)); // 真机基线：码 8 = 1000 Hz
        assert_eq!(rate_hz(0), None);
    }

    #[test]
    fn choices_cover_all_documented_codes() {
        let macros = vec![(1u8, "Macro 1".to_string())];
        let ch = fn_choices(&macros);
        let codes: Vec<u8> = ch.iter().map(|c| c.code).collect();
        for want in [0u8, 1, 2, 4, 8, 12, 16, 17, 18, 22, 30, 44, 47] {
            assert!(codes.contains(&want), "missing code {want}");
        }
        assert!(ch.iter().any(|c| c.key == "macro:1:Macro 1"));
        assert!(ch.iter().any(|c| c.key == "sniper:800" && c.data == [0x03, 0x20, 0x03, 0x20, 0]));
    }

    #[test]
    fn current_assignment_maps_back_to_choice() {
        let macros = vec![];
        assert_eq!(choice_key_for(1, &[1, 0, 0, 0, 0], &macros).as_deref(), Some("mouse:1"));
        assert_eq!(choice_key_for(4, &[255, 0, 0, 0, 0], &macros).as_deref(), Some("wheel:down"));
        assert_eq!(choice_key_for(22, &[1, 144, 1, 144, 0], &macros).as_deref(), Some("sniper:400"));
        assert_eq!(choice_key_for(8, &[0, 0xE9, 0, 0, 0], &macros).as_deref(), Some("media:233"));
        assert_eq!(choice_key_for(6, &[0, 0, 0, 0, 0], &macros), None); // 官方也不认识的 6
    }

    #[test]
    fn clamp_dpi_rounds_and_clamps() {
        assert_eq!(clamp_dpi(10, 50, 26000, 50), 50);
        assert_eq!(clamp_dpi(65535, 50, 26000, 50), 26000);
        assert_eq!(clamp_dpi(1612, 50, 26000, 50), 1600);
        assert_eq!(clamp_dpi(1625, 50, 26000, 50), 1650);
        assert_eq!(clamp_dpi(400, 50, 26000, 50), 400);
        // 上限不是 step 整数倍时也不能超过上限
        assert_eq!(clamp_dpi(25999, 50, 25990, 50), 25950);
    }

    #[test]
    fn effect_names_exist_for_defaults() {
        for id in DEFAULT_EFFECTS {
            assert!(effect_name_zh(*id).is_some(), "zh missing {id}");
            assert!(effect_name_en(*id).is_some(), "en missing {id}");
        }
    }
}
