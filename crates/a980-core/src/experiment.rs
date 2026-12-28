//! 实验性写入：官方网页驱动里有、但未在本机真机验证过的命令。
//!
//! 来源：dr.dareu.com 官方网页驱动（v1.3.26）的 `tgdevice.js` / `macro.js`：
//!
//! - 宏：`CLASS_MACRO=6`，`MCO_CMD_CREATE=2`（size 3，payload `00 id len_hi len_lo`）、
//!   `MCO_CMD_DELETE=3`（size 0，payload `00 id`）、`MCO_CMD_NAME=4`（multi-packet，
//!   addr=1，prefix `00 id`）、`MCO_CMD_MEMORY=5`（multi-packet，addr=2，prefix `00 id`）。
//!   官方 `SetMacroData` 的顺序是：`MacroCreate(id, len)` → `SetMacroName(id, "Macro id")`
//!   → `SetMacroData(id, data)`。
//! - 宏数据是平坦的事件流（见 [`MacroStep`] 的编解码）。
//! - LCD 亮度 `CLASS_LCD=11` / cmd 1：本机固件 1.2.1 读返回状态 0x05（不支持），
//!   写入同样只会在支持它的新固件上尝试。
//!
//! 本文件的所有写函数都只发命令，不负责读回校验；校验在调用方做（见 [`write_macro_verified`]）。

use crate::proto;
use crate::tg::*;

/// 宏类（CLASS_MACRO）
pub const CLS_MACRO: u8 = CLS_MCO;

pub const MCO_CMD_ID_LIST: u8 = 1;
pub const MCO_CMD_CREATE: u8 = 2;
pub const MCO_CMD_DELETE: u8 = 3;
pub const MCO_CMD_NAME: u8 = 4;
pub const MCO_CMD_MEMORY: u8 = 5;

/// 宏步骤：编辑用的一步动作
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacroStep {
    /// 键盘按下/抬起，usage 是 USB HID 键盘用法号（如 4 = A）
    Key { usage: u8, down: bool },
    /// 鼠标按键按下/抬起，btn 是掩码位：1 左、2 右、4 中、8 后、16 前
    Mouse { btn: u8, down: bool },
    /// 滚轮，正数向上、负数向下
    Wheel { delta: i8 },
    /// 延迟（毫秒）
    Delay { ms: u32 },
}

/// 事件类型常量（官方 `MACRO_EVENT_TYPE`）
pub const EV_BUTTON: u8 = 1;
pub const EV_WHEEL: u8 = 2;
pub const EV_CURSOR: u8 = 3;
pub const EV_KEY_MAKE: u8 = 4;
pub const EV_KEY_BREAK: u8 = 5;
pub const EV_MEDIA_MAKE: u8 = 8;
pub const EV_MEDIA_BREAK: u8 = 9;
pub const EV_DELAY_1: u8 = 10;
pub const EV_DELAY_2: u8 = 11;
pub const EV_DELAY_3: u8 = 12;
pub const EV_DELAY_RND: u8 = 13;
pub const EV_NA: u8 = 0;
pub const EV_END: u8 = 254;

/// 把编辑步骤编码成宏数据（与官方 `MacroContent2MacroData` 同款事件流）
pub fn encode_macro(steps: &[MacroStep]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut mask: u8 = 0;
    for st in steps {
        match *st {
            MacroStep::Key { usage, down } => {
                out.push(if down { EV_KEY_MAKE } else { EV_KEY_BREAK });
                out.push(usage);
            }
            MacroStep::Mouse { btn, down } => {
                let bit = btn & 0x1F;
                if bit == 0 {
                    continue;
                }
                if down {
                    mask |= bit;
                } else {
                    mask &= !bit;
                }
                out.push(EV_BUTTON);
                out.push(mask);
            }
            MacroStep::Wheel { delta } => {
                out.push(EV_WHEEL);
                out.push(delta as u8);
            }
            MacroStep::Delay { ms } => {
                if ms == 0 {
                    continue;
                }
                if ms < 0x100 {
                    out.push(EV_DELAY_1);
                    out.push(ms as u8);
                } else if ms < 0x1_0000 {
                    out.push(EV_DELAY_2);
                    out.push((ms >> 8) as u8);
                    out.push(ms as u8);
                } else if ms < 0x100_0000 {
                    out.push(EV_DELAY_3);
                    out.push((ms >> 16) as u8);
                    out.push((ms >> 8) as u8);
                    out.push(ms as u8);
                }
                // 超出 24 位的延迟截断到上限
                else {
                    out.push(EV_DELAY_3);
                    out.push(0xFF);
                    out.push(0xFF);
                    out.push(0xFF);
                }
            }
        }
    }
    out
}

/// 把宏数据解码回编辑步骤（与官方 `MacroData2MacroContent` 同款解析；无法识别的字节
/// 截断到该处为止，不猜）
pub fn decode_macro(data: &[u8]) -> Vec<MacroStep> {
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut mask: u8 = 0;
    while i < data.len() {
        let ev = data[i];
        match ev {
            EV_BUTTON => {
                if i + 1 >= data.len() {
                    break;
                }
                let st = data[i + 1];
                let diff = st ^ mask;
                if diff != 0 {
                    // 多个位同时变化时按位拆成多步
                    for bit in [1u8, 2, 4, 8, 16] {
                        if diff & bit != 0 {
                            out.push(MacroStep::Mouse { btn: bit, down: st & bit != 0 });
                        }
                    }
                }
                mask = st;
                i += 2;
            }
            EV_WHEEL => {
                if i + 1 >= data.len() {
                    break;
                }
                out.push(MacroStep::Wheel { delta: data[i + 1] as i8 });
                i += 2;
            }
            EV_CURSOR => i += 5,
            EV_KEY_MAKE | EV_KEY_BREAK => {
                if i + 1 >= data.len() {
                    break;
                }
                out.push(MacroStep::Key { usage: data[i + 1], down: ev == EV_KEY_MAKE });
                i += 2;
            }
            EV_MEDIA_MAKE | EV_MEDIA_BREAK => i += 3,
            EV_DELAY_1 => {
                if i + 1 >= data.len() {
                    break;
                }
                out.push(MacroStep::Delay { ms: data[i + 1] as u32 });
                i += 2;
            }
            EV_DELAY_2 => {
                if i + 2 >= data.len() {
                    break;
                }
                out.push(MacroStep::Delay { ms: ((data[i + 1] as u32) << 8) | data[i + 2] as u32 });
                i += 3;
            }
            EV_DELAY_3 => {
                if i + 3 >= data.len() {
                    break;
                }
                out.push(MacroStep::Delay {
                    ms: ((data[i + 1] as u32) << 16) | ((data[i + 2] as u32) << 8) | data[i + 3] as u32,
                });
                i += 4;
            }
            EV_DELAY_RND => i += 5,
            EV_NA | EV_END => break,
            _ => break,
        }
    }
    out
}

/// 创建/重设宏槽位（官方 `MacroCreate`）：`CLASS_MACRO` / cmd 2 / size 3 / `00 id lo hi`
pub fn macro_create(tg: &Tg, id: u8, len: u16) -> Result<(), String> {
    let pl = [0u8, id, (len >> 8) as u8, len as u8];
    tg.xchg(CLS_MACRO, MCO_CMD_CREATE | SET, 3, 0, &pl)?;
    Ok(())
}

/// 删除宏槽位（官方 `MacroDelete`）：`CLASS_MACRO` / cmd 3 / size 0 / `00 id`
pub fn macro_delete(tg: &Tg, id: u8) -> Result<(), String> {
    tg.xchg(CLS_MACRO, MCO_CMD_DELETE | SET, 0, 0, &[0, id])?;
    Ok(())
}

/// 写宏名称（官方 `SetMacroName`）：multi-packet，addr=1，prefix `00 id`
pub fn set_macro_name(tg: &Tg, id: u8, name: &[u8]) -> Result<(), String> {
    tg.multi_set(CLS_MACRO, MCO_CMD_NAME | SET, &[id], name, 1, 0)
}

/// 写宏数据（官方 `SetMacroData`）：multi-packet，addr=2，prefix `00 id`
pub fn set_macro_data(tg: &Tg, id: u8, data: &[u8]) -> Result<(), String> {
    tg.multi_set(CLS_MACRO, MCO_CMD_MEMORY | SET, &[id], data, 2, 0)
}

/// 完整重写一个宏并读回校验：`MacroCreate(len)` → `SetMacroName` → `SetMacroData` → 读回名称与数据。
/// 任何一步读回对不上都返回错误（由调用方决定是否回滚）。
pub fn write_macro_verified(tg: &Tg, id: u8, name: &str, data: &[u8]) -> Result<(), String> {
    macro_create(tg, id, data.len() as u16)?;
    set_macro_name(tg, id, name.as_bytes())?;
    set_macro_data(tg, id, data)?;
    let back_name = proto::macro_name(tg, id)?;
    if back_name != name {
        return Err(format!("宏 {} 名称读回不一致：写 {:?}，读回 {:?}", id, name, back_name));
    }
    let back = proto::macro_data(tg, id)?;
    if back.len() != data.len() {
        return Err(format!("宏 {} 数据长度读回不一致：写 {} 字节，读回 {} 字节", id, data.len(), back.len()));
    }
    if &back != data {
        // 固件可能在数据尾部补齐 0；只接受"读回前缀等于写入数据 + 余下全 0"
        let tail_zero = back[data.len()..].iter().all(|b| *b == 0);
        let prefix_ok = &back[..data.len()] == data;
        if !(tail_zero && prefix_ok) {
            return Err(format!("宏 {} 数据读回不一致", id));
        }
    }
    Ok(())
}

/// 删除宏并确认它已不在列表里
pub fn delete_macro_verified(tg: &Tg, id: u8) -> Result<(), String> {
    macro_delete(tg, id)?;
    let ids = proto::macro_ids(tg)?;
    if ids.contains(&id) {
        return Err(format!("宏 {} 删除后仍在列表里", id));
    }
    Ok(())
}

/// 写 LCD 亮度（只在新固件上可能有效；本机 1.2.1 返回 0x05）
pub fn set_lcd_bright_raw(tg: &Tg, v: u8) -> Result<(), String> {
    proto::set_lcd_bright(tg, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_roundtrip_simple() {
        let steps = vec![
            MacroStep::Key { usage: 4, down: true },
            MacroStep::Delay { ms: 50 },
            MacroStep::Key { usage: 4, down: false },
            MacroStep::Mouse { btn: 1, down: true },
            MacroStep::Mouse { btn: 1, down: false },
            MacroStep::Wheel { delta: -1 },
            MacroStep::Delay { ms: 300 },
            MacroStep::Delay { ms: 70000 },
        ];
        let data = encode_macro(&steps);
        assert_eq!(decode_macro(&data), steps);
    }

    #[test]
    fn macro_encoding_matches_official_layout() {
        let data = encode_macro(&[
            MacroStep::Key { usage: 0x04, down: true },
            MacroStep::Delay { ms: 20 },
            MacroStep::Key { usage: 0x04, down: false },
        ]);
        assert_eq!(data, vec![EV_KEY_MAKE, 0x04, EV_DELAY_1, 20, EV_KEY_BREAK, 0x04]);
    }

    #[test]
    fn mouse_button_mask_is_cumulative() {
        // 按下左键再按下右键：状态掩码累加 1 → 3；松开左键：3 → 2
        let data = encode_macro(&[
            MacroStep::Mouse { btn: 1, down: true },
            MacroStep::Mouse { btn: 2, down: true },
            MacroStep::Mouse { btn: 1, down: false },
        ]);
        assert_eq!(data, vec![EV_BUTTON, 1, EV_BUTTON, 3, EV_BUTTON, 2]);
        let back = decode_macro(&data);
        assert_eq!(
            back,
            vec![
                MacroStep::Mouse { btn: 1, down: true },
                MacroStep::Mouse { btn: 2, down: true },
                MacroStep::Mouse { btn: 1, down: false },
            ]
        );
    }

    #[test]
    fn delay_widths_pick_smallest_encoding() {
        assert_eq!(encode_macro(&[MacroStep::Delay { ms: 255 }]), vec![EV_DELAY_1, 255]);
        assert_eq!(encode_macro(&[MacroStep::Delay { ms: 256 }]), vec![EV_DELAY_2, 1, 0]);
        assert_eq!(encode_macro(&[MacroStep::Delay { ms: 65536 }]), vec![EV_DELAY_3, 1, 0, 0]);
        assert_eq!(encode_macro(&[MacroStep::Delay { ms: 0 }]), Vec::<u8>::new());
        assert_eq!(encode_macro(&[MacroStep::Delay { ms: 0x1FF_FFFF }]), vec![EV_DELAY_3, 0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn decode_stops_on_unknown_event() {
        let data = vec![EV_KEY_MAKE, 4, 0x99, EV_KEY_BREAK, 4];
        assert_eq!(decode_macro(&data), vec![MacroStep::Key { usage: 4, down: true }]);
    }

    #[test]
    fn decode_tolerates_truncated_tail() {
        assert_eq!(decode_macro(&[EV_KEY_MAKE]), Vec::<MacroStep>::new());
        assert_eq!(decode_macro(&[EV_DELAY_2, 1]), Vec::<MacroStep>::new());
    }

    #[test]
    fn wheel_is_signed() {
        let d = encode_macro(&[MacroStep::Wheel { delta: -3 }]);
        assert_eq!(d, vec![EV_WHEEL, 0xFD]);
        assert_eq!(decode_macro(&d), vec![MacroStep::Wheel { delta: -3 }]);
    }
}
