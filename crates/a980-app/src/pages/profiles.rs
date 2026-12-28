//! 配置档页：配置档列表与切换（切换需确认）。

use cpui::t;
use super::theme::*;
use crate::state::UiState;
use crate::worker::WriteCmd;
use cpui::{IconName, Ui};

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let s = st.snap.clone();
    if !s.connected {
        ui.alert(t!("tip-disconnected-hint")).warning();
    }
    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Layers, t!("profile-title").to_string());
        note(ui, t!("profile-hint").to_string());
        ui.separator();
        if s.profiles.is_empty() {
            note(ui, if s.connected { t!("buttons-none").to_string() } else { t!("buttons-empty").to_string() });
            return;
        }
        let active = s.profile_active;
        let mut pending: Option<u8> = None;
        ui.column().w_fill().gap(6).children(|ui| {
            for id in &s.profiles {
                let is_cur = *id == active;
                ui.key(*id, |ui| {
                    ui.row().w_fill().items_center().gap(10).px(12).py(8).rounded(8).bg_muted().children(|ui| {
                        ui.text(t!("profile-item", id = *id).to_string());
                        if is_cur {
                            ui.badge(t!("perf-stage-current")).success();
                        }
                        ui.spacer();
                        if !is_cur {
                            if ui.button(t!("profile-switch")).small().outline().disabled(!s.connected).clicked() {
                                pending = Some(*id);
                            }
                        }
                    });
                });
            }
        });
        if let Some(id) = pending {
            st.pending_profile = Some(id);
        }
        ui.separator();
        note(ui, t!("profile-note").to_string());
        note(ui, t!("profile-active", id = active).to_string());
    });

    if let Some(id) = st.pending_profile {
        let ok = ui
            .alert_dialog("profile-switch", t!("profile-switch-confirm-title", id = id).to_string())
            .description(t!("profile-switch-confirm-desc").to_string())
            .confirm(t!("profile-switch").to_string())
            .cancel(t!("common-cancel").to_string())
            .confirmed();
        if ok {
            st.write(WriteCmd::SetProfile { id });
            st.pending_profile = None;
            st.dpi_draft = None;
            st.buttons_from_snap = false;
            st.lighting = crate::state::LightingDraft::default();
        } else if !ui.is_dialog_open("profile-switch") {
            st.pending_profile = None;
        }
    }
}
