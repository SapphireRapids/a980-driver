//! 宏页：列表（只读名称/长度）+ 实验性编辑器（键/鼠标/滚轮/延迟步骤 → 写宏/删宏）。

use cpui::t;
use super::theme::*;
use crate::state::UiState;
use crate::worker::ExperimentalCmd;
use a980_core::experiment::MacroStep;
use a980_core::tables;
use cpui::{IconName, Ui};

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let s = st.snap.clone();
    let zh = st.lang_tag.starts_with("zh");
    let allow_exp = st.settings.allow_experimental;

    if !s.connected {
        ui.alert(t!("tip-disconnected-hint")).warning();
    }
    if !allow_exp {
        ui.alert(t!("macro-experimental-off").to_string());
    }

    // ---------- 设备上的宏列表 ----------
    ui.card().children(|ui| {
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            heading_with_icon(ui, IconName::Repeat, t!("macro-list-title").to_string());
            experimental_badge(ui);
            ui.spacer();
            if ui.button(t!("macro-new")).small().icon(IconName::Plus).clicked() {
                let next_id = (s.macros.iter().map(|m| m.id).max().unwrap_or(0) + 1).min(16);
                st.macro_draft = crate::state::MacroDraft {
                    id: next_id,
                    name: format!("Macro {}", next_id),
                    steps: Vec::new(),
                    dirty: true,
                    is_new: true,
                    loaded: false,
                };
                st.macro_selected = Some(next_id);
            }
        });
        ui.separator();
        if s.macros.is_empty() {
            note(ui, t!("macro-empty").to_string());
        } else {
            ui.column().w_fill().gap(4).children(|ui| {
                for m in &s.macros {
                    ui.key(m.id, |ui| {
                        ui.row().w_fill().items_center().gap(8).px(10).py(6).rounded(6).bg_muted().children(|ui| {
                            ui.text(format_args!("#{}", m.id)).mono().muted();
                            ui.text(m.name.clone());
                            ui.spacer();
                            ui.text(t!("macro-size", n = m.size).to_string()).text_sm().muted();
                            if ui.button(t!("macro-edit")).small().outline().clicked() {
                                let id = m.id;
                                st.macro_draft = crate::state::MacroDraft {
                                    id,
                                    name: m.name.clone(),
                                    steps: Vec::new(),
                                    dirty: false,
                                    is_new: false,
                                    loaded: false,
                                };
                                st.macro_selected = Some(id);
                            }
                            if ui.button(t!("macro-load")).small().ghost().disabled(!s.connected).clicked() {
                                st.send(crate::worker::WorkerCmd::LoadMacro { id: m.id });
                            }
                        });
                    });
                }
            });
        }
    });

    // ---------- 编辑器 ----------
    ui.card().children(|ui| {
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            heading_with_icon(ui, IconName::Edit, format!("{} #{}", t!("macro-edit"), st.macro_draft.id));
            experimental_badge(ui);
            ui.spacer();
            note(ui, t!("macro-slot").to_string());
            let mut id = st.macro_draft.id as u32;
            if ui.number_input(&mut id, 1..=16).w(72).small().changed() {
                st.macro_draft.id = id as u8;
            }
        });
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            ui.text(t!("macro-name-label")).muted().w(90);
            let mut name = st.macro_draft.name.clone();
            if ui.text_input(&mut name).placeholder("Macro 1").w(260).changed() {
                st.macro_draft.name = name;
                st.macro_draft.dirty = true;
            }
        });

        ui.separator();
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            ui.heading(t!("macro-steps").to_string());
            ui.spacer();
            let can_edit = allow_exp;
            if ui.button(t!("macro-add-key-down")).small().disabled(!can_edit).clicked() {
                st.macro_draft.steps.push(MacroStep::Key { usage: 0x04, down: true });
            }
            if ui.button(t!("macro-add-key-up")).small().disabled(!can_edit).clicked() {
                st.macro_draft.steps.push(MacroStep::Key { usage: 0x04, down: false });
            }
            if ui.button(t!("macro-add-mouse-down")).small().disabled(!can_edit).clicked() {
                st.macro_draft.steps.push(MacroStep::Mouse { btn: 1, down: true });
            }
            if ui.button(t!("macro-add-mouse-up")).small().disabled(!can_edit).clicked() {
                st.macro_draft.steps.push(MacroStep::Mouse { btn: 1, down: false });
            }
            if ui.button(t!("macro-add-wheel")).small().disabled(!can_edit).clicked() {
                st.macro_draft.steps.push(MacroStep::Wheel { delta: 1 });
            }
            if ui.button(t!("macro-add-delay")).small().disabled(!can_edit).clicked() {
                st.macro_draft.steps.push(MacroStep::Delay { ms: 50 });
            }
        });

        if st.macro_draft.steps.is_empty() {
            note(ui, t!("macro-steps-empty").to_string());
        } else {
            let mut remove: Option<usize> = None;
            let mut move_up: Option<usize> = None;
            let mut move_down: Option<usize> = None;
            let n = st.macro_draft.steps.len();
            let mut steps = st.macro_draft.steps.clone();
            ui.column().w_fill().gap(4).children(|ui| {
                for (i, step) in steps.iter_mut().enumerate() {
                    ui.key(i, |ui| {
                        ui.row().w_fill().items_center().gap(8).px(10).py(5).rounded(6).bg_muted().children(|ui| {
                            ui.text(format_args!("{:02}", i + 1)).mono().muted().w(24);
                            match step {
                                MacroStep::Key { usage, down } => {
                                    ui.text(t!("macro-step-key").to_string()).w(60);
                                    let mut u = *usage as u32;
                                    let mut hide = false;
                                    if ui.number_input(&mut u, 4..=231).w(72).small().changed() {
                                        *usage = u as u8;
                                    }
                                    if *usage > 0xA4 {
                                        hide = true;
                                    }
                                    let _ = hide;
                                    ui.text(t!("macro-step-key").to_string() + " usage").text_sm().muted();
                                    ui.text(tables::key_usage_name(*usage).unwrap_or("?").to_string()).text_sm();
                                    let mut d = *down;
                                    let label_dn = if *down { t!("macro-key-down").to_string() } else { t!("macro-key-up").to_string() };
                                    if ui.switch(&mut d, label_dn).changed() {
                                        *down = d;
                                    }
                                }
                                MacroStep::Mouse { btn, down } => {
                                    ui.text(t!("macro-step-mouse").to_string()).w(60);
                                    let mask = *btn;
                                    let name = tables::macro_mouse_btn_name(mask, zh);
                                    let opts: Vec<(u8, String)> = [1u8, 2, 4, 8, 16]
                                        .iter()
                                        .map(|b| (*b, tables::macro_mouse_btn_name(*b, zh)))
                                        .collect();
                                    let mut sel = mask;
                                    if ui.select(&mut sel, &opts).w(140).small().changed() {
                                        *btn = sel;
                                    }
                                    let _ = name;
                                    let mut d = *down;
                                    let label_dn = if *down { t!("macro-key-down").to_string() } else { t!("macro-key-up").to_string() };
                                    if ui.switch(&mut d, label_dn).changed() {
                                        *down = d;
                                    }
                                }
                                MacroStep::Wheel { delta } => {
                                    ui.text(t!("macro-step-wheel").to_string()).w(60);
                                    ui.text(t!("macro-wheel-delta").to_string()).text_sm().muted();
                                    let mut v = *delta as i32;
                                    if ui.number_input(&mut v, -127..=127).w(80).small().changed() {
                                        *delta = v as i8;
                                    }
                                }
                                MacroStep::Delay { ms } => {
                                    ui.text(t!("macro-step-delay").to_string()).w(60);
                                    let mut v = *ms;
                                    let max = 16_777_215u32;
                                    if ui.number_input(&mut v, 0..=max).step(10).w(120).small().changed() {
                                        *ms = v;
                                    }
                                    ui.text(t!("macro-delay-ms").to_string()).text_sm().muted();
                                }
                            }
                            ui.spacer();
                            if ui.button("↑").small().ghost().disabled(!allow_exp || i == 0).tooltip(t!("macro-move-up").to_string()).clicked() {
                                move_up = Some(i);
                            }
                            if ui.button("↓").small().ghost().disabled(!allow_exp || i + 1 >= n).tooltip(t!("macro-move-down").to_string()).clicked() {
                                move_down = Some(i);
                            }
                            if ui.button(t!("macro-delete-step")).small().ghost().icon(IconName::Trash).disabled(!allow_exp).clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                }
            });
            st.macro_draft.steps = steps;
            if let Some(i) = remove {
                st.macro_draft.steps.remove(i);
                st.macro_draft.dirty = true;
            }
            if let Some(i) = move_up {
                if i > 0 {
                    st.macro_draft.steps.swap(i, i - 1);
                    st.macro_draft.dirty = true;
                }
            }
            if let Some(i) = move_down {
                if i + 1 < st.macro_draft.steps.len() {
                    st.macro_draft.steps.swap(i, i + 1);
                    st.macro_draft.dirty = true;
                }
            }
        }

        ui.separator();
        let encoded_len = a980_core::experiment::encode_macro(&st.macro_draft.steps).len();
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            note(ui, t!("macro-size", n = encoded_len).to_string());
            if st.macro_draft.dirty {
                ui.badge("未写入").warning();
            }
            ui.spacer();
            let delete_enabled = allow_exp && s.connected && st.macro_selected.is_some();
            if ui.button(t!("macro-delete")).danger().outline().disabled(!delete_enabled).clicked() {
                ui.open_dialog("macro-delete-confirm");
            }
            let write_enabled = allow_exp && s.connected && !st.macro_draft.name.trim().is_empty() && encoded_len > 0;
            if ui.button(t!("macro-write")).primary().disabled(!write_enabled).clicked() {
                ui.open_dialog("macro-write-confirm");
            }
        });
        if !allow_exp {
            note(ui, t!("macro-experimental-off").to_string());
        }
    });

    // ---------- 确认框 ----------
    let draft_id = st.macro_draft.id;
    let draft_name = st.macro_draft.name.clone();
    let draft_len = a980_core::experiment::encode_macro(&st.macro_draft.steps).len();
    let write_ok = ui
        .alert_dialog("macro-write-confirm", t!("macro-write-confirm-title").to_string())
        .description(
            t!("macro-write-confirm-desc", name = draft_name, id = draft_id, n = draft_len).to_string(),
        )
        .confirm(t!("macro-write").to_string())
        .cancel(t!("common-cancel").to_string())
        .confirmed();
    if write_ok {
        let steps = st.macro_draft.steps.clone();
        let name = st.macro_draft.name.clone();
        let id = st.macro_draft.id;
        st.experimental(ExperimentalCmd::WriteMacro { id, name, steps });
        st.macro_draft.dirty = false;
    }
    let del_ok = ui
        .alert_dialog("macro-delete-confirm", t!("macro-delete-confirm-title").to_string())
        .description(t!("macro-delete-confirm-desc", id = draft_id).to_string())
        .confirm(t!("macro-delete").to_string())
        .cancel(t!("common-cancel").to_string())
        .danger()
        .confirmed();
    if del_ok {
        if let Some(id) = st.macro_selected {
            st.experimental(ExperimentalCmd::DeleteMacro { id });
        }
    }
}
