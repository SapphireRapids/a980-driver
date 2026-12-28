//! 按键页：15 个按键的功能分配（下拉选择 → 写 → 读回）。

use cpui::t;
use super::theme::*;
use crate::state::{ensure_buttons_draft, macro_pairs, UiState};
use crate::worker::WriteCmd;
use a980_core::model::Button;
use a980_core::tables::{self, FnChoice};
use cpui::Ui;

/// 把 (code, data) 翻译成可读描述
pub fn function_description(code: u8, data: &[u8], macros: &[(u8, String)], zh: bool) -> String {
    let d = |i: usize| data.get(i).copied().unwrap_or(0);
    match code {
        tables::func::OFF => if zh { "禁用".into() } else { "Off".into() },
        tables::func::MOUSE => {
            let name = tables::MOUSE_BTN_NAMES
                .iter()
                .find(|(id, _, _)| *id == d(0))
                .map(|(_, z, e)| if zh { *z } else { *e })
                .unwrap_or("");
            if zh { format!("鼠标 · {}", name) } else { format!("Mouse · {}", name) }
        }
        tables::func::DOUBLE => if zh { "双击".into() } else { "Double click".into() },
        tables::func::WHEEL => {
            let dir = if d(0) == 255 { if zh { "下" } else { "down" } } else { if zh { "上" } else { "up" } };
            if zh { format!("滚轮 · {}", dir) } else { format!("Wheel · {}", dir) }
        }
        tables::func::MEDIA => {
            let usage = ((d(0) as u16) << 8) | d(1) as u16;
            let name = tables::media_name(usage, zh).map(|s| s.to_string()).unwrap_or_else(|| format!("#{}", usage));
            if zh { format!("多媒体 · {}", name) } else { format!("Media · {}", name) }
        }
        tables::func::MACRO => {
            let id = d(0);
            let name = macros.iter().find(|(mid, _)| *mid == id).map(|(_, n)| n.clone()).unwrap_or_else(|| format!("#{}", id));
            if zh { format!("宏 · {}", name) } else { format!("Macro · {}", name) }
        }
        tables::func::DPI_UP => if zh { "DPI 档位 +".into() } else { "DPI +".into() },
        tables::func::DPI_DOWN => if zh { "DPI 档位 −".into() } else { "DPI −".into() },
        tables::func::DPI_STAGE => {
            let n = if d(0) == 0 { 1 } else { d(0) };
            if zh { format!("切换到第 {} 档", n) } else { format!("Switch to stage {}", n) }
        }
        tables::func::SNIPER => {
            let dpi = ((d(0) as u16) << 8) | d(1) as u16;
            if zh { format!("狙击 {} DPI", dpi) } else { format!("Sniper {} DPI", dpi) }
        }
        tables::func::LIGHTING_MODE => if zh { "灯效切换".into() } else { "Lighting mode".into() },
        tables::func::WIN_LOCK => if zh { "Win 键锁定".into() } else { "Win key lock".into() },
        tables::func::RESET => if zh { "恢复出厂".into() } else { "Factory reset".into() },
        other => if zh { format!("功能 #{}", other) } else { format!("Function #{}", other) },
    }
}

/// 选项 key → 显示文本（按当前语言）
pub fn choice_label(key: &str, macros: &[(u8, String)], zh: bool) -> String {
    if key == "off" {
        return if zh { "禁用".into() } else { "Off".into() };
    }
    if let Some(rest) = key.strip_prefix("mouse:") {
        let id: u8 = rest.parse().unwrap_or(0);
        let name = tables::MOUSE_BTN_NAMES
            .iter()
            .find(|(i, _, _)| *i == id)
            .map(|(_, z, e)| if zh { *z } else { *e })
            .unwrap_or("");
        return if zh { format!("鼠标 · {}", name) } else { format!("Mouse · {}", name) };
    }
    if key == "double" {
        return if zh { "双击".into() } else { "Double click".into() };
    }
    if key == "wheel:up" {
        return if zh { "滚轮 · 上".into() } else { "Wheel · up".into() };
    }
    if key == "wheel:down" {
        return if zh { "滚轮 · 下".into() } else { "Wheel · down".into() };
    }
    if key == "dpi_up" {
        return if zh { "DPI 档位 +".into() } else { "DPI +".into() };
    }
    if key == "dpi_down" {
        return if zh { "DPI 档位 −".into() } else { "DPI −".into() };
    }
    if let Some(n) = key.strip_prefix("stage:") {
        let n: u8 = n.parse().unwrap_or(1);
        return if zh { format!("切换到第 {} 档", n) } else { format!("Switch to stage {}", n) };
    }
    if let Some(d) = key.strip_prefix("sniper:") {
        return if zh { format!("狙击 {} DPI", d) } else { format!("Sniper {} DPI", d) };
    }
    if let Some(u) = key.strip_prefix("media:") {
        let usage: u16 = u.parse().unwrap_or(0);
        let name = tables::media_name(usage, zh).unwrap_or("");
        return if zh { format!("多媒体 · {}", name) } else { format!("Media · {}", name) };
    }
    if let Some(rest) = key.strip_prefix("macro:") {
        let mut it = rest.splitn(2, ':');
        let id: u8 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let name = macros
            .iter()
            .find(|(m, _)| *m == id)
            .map(|(_, n)| n.clone())
            .or_else(|| it.next().map(|s| s.to_string()))
            .unwrap_or_else(|| format!("#{}", id));
        return if zh { format!("宏 · {}", name) } else { format!("Macro · {}", name) };
    }
    if key == "lighting" {
        return if zh { "灯效切换".into() } else { "Lighting mode".into() };
    }
    if key == "win_lock" {
        return if zh { "Win 键锁定".into() } else { "Win key lock".into() };
    }
    if key == "reset" {
        return if zh { "恢复出厂".into() } else { "Factory reset".into() };
    }
    if key == "custom" {
        return if zh { "固件专有（只读）".into() } else { "Firmware-specific (read-only)".into() };
    }
    key.to_string()
}

/// 选项 key → (code, data)
fn choice_to_data(key: &str, choices: &[FnChoice]) -> Option<(u8, [u8; 5])> {
    choices.iter().find(|c| c.key == key).map(|c| (c.code, c.data))
}

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let s = st.snap.clone();
    let zh = st.lang_tag.starts_with("zh");
    if !s.connected {
        ui.alert(t!("tip-disconnected-hint").to_string()).warning();
    }
    ensure_buttons_draft(st);
    let macros = macro_pairs(&s);
    let choices = tables::fn_choices(&macros);
    let dev_buttons: Vec<Button> = s.buttons.clone();

    let mut writes: Vec<(u8, u8, Vec<u8>)> = Vec::new();
    ui.card().children(|ui| {
        heading_with_icon(ui, cpui::IconName::Mouse, t!("btn-page-title").to_string());
        note(ui, t!("btn-page-hint").to_string());
        ui.separator();
        if st.buttons_draft.is_empty() {
            note(ui, if s.connected { t!("buttons-none").to_string() } else { t!("buttons-empty").to_string() });
            return;
        }
        ui.column().w_fill().gap(6).children(|ui| {
            for d in st.buttons_draft.iter_mut() {
                let label = if zh { tables::button_label_zh(d.id) } else { tables::button_label_en(d.id) };
                ui.key(d.id, |ui| {
                    ui.row().w_fill().items_center().gap(10).px(10).py(6).rounded(6).bg_muted().children(|ui| {
                        ui.text(label).w(150);
                        // 固件专有功能码：只读展示
                        let dev_cur = dev_buttons.iter().find(|b| b.id == d.id).cloned();
                        let is_custom = d.key.is_none();
                        if is_custom {
                            ui.text(choice_label("custom", &macros, zh)).muted();
                            return;
                        }
                        let mut sel = d.selected.clone();
                        let opts: Vec<(String, String)> = choices
                            .iter()
                            .map(|c| (c.key.clone(), choice_label(&c.key, &macros, zh)))
                            .collect();
                        let resp = ui.select(&mut sel, &opts).w_fill();
                        if resp.changed() && sel != d.selected {
                            if let Some((code, data)) = choice_to_data(&sel, &choices) {
                                // 该按键当前读到的就是 sel 对应的功能 → 不写
                                let current_matches = dev_cur
                                    .as_ref()
                                    .map(|b| b.code == code && b.data.len() >= 5 && b.data[..5] == data[..])
                                    .unwrap_or(false);
                                if !current_matches {
                                    writes.push((d.id, code, data.to_vec()));
                                }
                            }
                            d.selected = sel;
                        }
                    });
                });
            }
        });
    });
    for (btn, code, data) in writes {
        st.write(WriteCmd::SetButton { btn, code, data });
        st.buttons_from_snap = false;
    }
}
