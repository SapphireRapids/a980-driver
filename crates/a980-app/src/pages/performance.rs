//! 性能页：回报率、DPI 5 档（X/Y 可联动）、切换当前档、配置档。

use cpui::t;
use super::theme::*;
use crate::state::{ensure_buttons_draft, UiState};
use crate::worker::WriteCmd;
use a980_core::tables;
use cpui::Ui;

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let s = st.snap.clone();
    let connected = s.connected;

    if !connected {
        ui.alert(t!("tip-disconnected-hint")).warning();
    }

    // ---------- 回报率 ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, cpui::IconName::Zap, t!("perf-rate-title").to_string());
        note(ui, t!("perf-rate-hint").to_string());
        let cur_hz = tables::rate_hz(s.rate.rate).unwrap_or(0);
        let mut selected_choice: u16 = cur_hz;
        let changed = ui
            .segmented(&mut selected_choice)
            .w_fill()
            .aria_label(t!("perf-rate-title").to_string())
            .children(|g| {
                for (code, hz) in tables::RATES {
                    let _ = code;
                    g.item(*hz, format_args!("{hz}"));
                }
            });
        if changed && selected_choice != cur_hz && connected {
            if let Some(code) = tables::rate_code(selected_choice) {
                st.write(WriteCmd::SetRate { usb: s.rate.usb, rate: code });
            }
        }
        note(ui, t!("perf-rate-current", hz = cur_hz).to_string());
    });

    // ---------- DPI ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, cpui::IconName::Cpu, t!("perf-dpi-title").to_string());
        note(ui, t!("perf-dpi-hint").to_string());
        if connected && s.dpi.count > 0 {
            // 草稿：首次进入或设备值变化（写入成功后的回读）时从快照初始化
            if st.dpi_draft.is_none() {
                st.dpi_draft = Some((s.dpi.x.clone(), s.dpi.y.clone(), s.dpi.stage));
                st.dpi_dirty = false;
            }
            let max = if s.sensor.max > 0 { s.sensor.max } else { 26000 };
            let step = if s.sensor.step > 0 { s.sensor.step } else { 50 };
            let min = step.max(50);
            {
                let mut link = st.dpi_link;
                if ui.switch(&mut link, t!("perf-dpi-link").to_string()).changed() {
                    st.dpi_link = link;
                }
            }
            let mut save = false;
            let mut set_stage: Option<usize> = None;
            let mut changes: Vec<(usize, bool, u16)> = Vec::new();
            {
                let (xs, ys, cur_stage) = st.dpi_draft.as_mut().unwrap();
                let count = s.dpi.count.min(5);
                ui.column().w_fill().gap(8).children(|ui| {
                    for i in 0..count {
                        let is_cur = *cur_stage == i + 1;
                        let mut xv = xs.get(i).copied().unwrap_or(800);
                        let mut yv = ys.get(i).copied().unwrap_or(800);
                        ui.key(i, |ui| {
                            ui.row().w_fill().items_center().gap(8).px(10).py(6).rounded(6).bg_muted().children(|ui| {
                                ui.text(format_args!("{}", t!("perf-stage", n = i + 1))).w(64);
                                ui.text("X").text_sm().muted();
                                let xch = ui.number_input(&mut xv, min..=max).step(step).w(104).small().changed();
                                ui.text("Y").text_sm().muted();
                                let ych = ui.number_input(&mut yv, min..=max).step(step).w(104).small().changed();
                                if xch {
                                    changes.push((i, true, xv));
                                }
                                if ych {
                                    changes.push((i, false, yv));
                                }
                                ui.spacer();
                                if is_cur {
                                    ui.badge(t!("perf-stage-current")).success();
                                } else if ui.button(t!("perf-stage-set")).small().outline().clicked() {
                                    set_stage = Some(i + 1);
                                }
                            });
                        });
                    }
                });
            }
            // 把编辑结果写回草稿（X/Y 联动时同步另一边）
            if let Some((xs, ys, _)) = st.dpi_draft.as_mut() {
                for (i, is_x, v) in changes {
                    if is_x {
                        if i < xs.len() {
                            xs[i] = v;
                        }
                        if st.dpi_link && i < ys.len() {
                            ys[i] = v;
                        }
                    } else {
                        if i < ys.len() {
                            ys[i] = v;
                        }
                        if st.dpi_link && i < xs.len() {
                            xs[i] = v;
                        }
                    }
                }
            }
            if let Some(new_stage) = set_stage {
                if let Some((_, _, stage)) = st.dpi_draft.as_mut() {
                    *stage = new_stage;
                }
            }
            // 是否与设备当前值不同
            let dirty_now = st
                .dpi_draft
                .as_ref()
                .map(|(xs, ys, stage)| {
                    let same_xy = xs.iter().zip(s.dpi.x.iter()).all(|(a, b)| a == b)
                        && ys.iter().zip(s.dpi.y.iter()).all(|(a, b)| a == b)
                        && xs.len() == s.dpi.x.len()
                        && ys.len() == s.dpi.y.len();
                    !same_xy || *stage != s.dpi.stage
                })
                .unwrap_or(false);
            st.dpi_dirty = dirty_now;
            let pending = st.dpi_pending_write;
            // 写 DPI / 切档按钮
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                if pending {
                    ui.spinner().size(14);
                    note(ui, t!("common-applying").to_string());
                } else if st.dpi_dirty {
                    ui.badge(t!("perf-dpi-unsaved")).warning();
                }
                ui.spacer();
                if ui
                    .button(t!("perf-dpi-save"))
                    .primary()
                    .loading(pending)
                    .disabled(!connected || st.dpi_draft.is_none() || pending)
                    .clicked()
                {
                    save = true;
                }
            });
            let trigger = save || set_stage.is_some();
            if trigger && !pending {
                if let Some((xs, ys, stage)) = st.dpi_draft.clone() {
                    let xs2: Vec<u16> = xs.iter().copied().map(|v| tables::clamp_dpi(v, min, max, step)).collect();
                    let ys2: Vec<u16> = ys.iter().copied().map(|v| tables::clamp_dpi(v, min, max, step)).collect();
                    let ys2 = if st.dpi_link { xs2.clone() } else { ys2 };
                    st.write(WriteCmd::SetDpi { x: xs2, y: ys2, stage: stage as u8 });
                    st.dpi_pending_write = true;
                }
            }
        } else {
            note(ui, if connected { t!("buttons-none").to_string() } else { t!("buttons-empty").to_string() });
        }

        if !s.profiles.is_empty() {
            ui.separator();
            ui.heading(t!("perf-profile-title").to_string());
            note(ui, t!("perf-profile-hint").to_string());
            let mut cur = s.profile_active;
            let changed = ui
                .segmented(&mut cur)
                .w_fill()
                .aria_label(t!("perf-profile-title").to_string())
                .children(|g| {
                    for id in &s.profiles {
                        g.item(*id, format_args!("{}", t!("perf-profile-item", id = *id)));
                    }
                });
            if changed && cur != s.profile_active && connected {
                st.pending_profile = Some(cur);
            }
        }
    });

    // 配置切换确认框
    if let Some(id) = st.pending_profile {
        let confirmed = ui
            .alert_dialog("profile-switch", t!("profile-switch-confirm-title", id = id).to_string())
            .description(t!("profile-switch-confirm-desc").to_string())
            .confirm(t!("profile-switch").to_string())
            .cancel(t!("common-cancel").to_string())
            .confirmed();
        if confirmed {
            st.write(WriteCmd::SetProfile { id });
            st.pending_profile = None;
            st.dpi_draft = None;
            st.buttons_from_snap = false;
        } else if !ui.is_dialog_open("profile-switch") {
            st.pending_profile = None;
        }
    }

    // 让按键页的草稿在配置切换/写入后重建
    let _ = ensure_buttons_draft;
}
