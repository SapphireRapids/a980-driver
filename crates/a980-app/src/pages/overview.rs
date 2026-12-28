//! 概览页：设备信息 + 15 个按键的当前功能。

use cpui::t;
use super::theme::*;
use crate::state::{macro_pairs, UiState};
use a980_core::tables;
use cpui::Ui;

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let zh = st.lang_tag.starts_with("zh");
    let s = st.snap.clone();

    if s.connected && !s.verified_model {
        ui.alert(t!("tip-unverified-model")).warning();
    }

    ui.card().children(|ui| {
        heading_with_icon(ui, cpui::IconName::Usb, t!("card-overview-title").to_string());
        ui.separator();
        let state_txt = if s.connected { t!("ov-state-on").to_string() } else { t!("ov-state-off").to_string() };
        kv_row(ui, t!("ov-state").to_string(), state_txt);
        kv_row(ui, t!("ov-interface").to_string(), if s.interface.is_empty() { "—".into() } else { s.interface.clone() });
        kv_row(ui, t!("ov-fw").to_string(), if s.fw.is_empty() { "—".into() } else { s.fw.clone() });
        kv_row(ui, t!("ov-hw").to_string(), if s.hw.is_empty() { "—".into() } else { s.hw.clone() });
        kv_row(
            ui,
            t!("ov-sn").to_string(),
            if s.sn.is_empty() { t!("ov-sn-empty").to_string() } else { s.sn.clone() },
        );
        if s.sensor.max > 0 || s.sensor.model > 0 {
            kv_row(
                ui,
                t!("ov-sensor").to_string(),
                t!("ov-sensor-value", model = s.sensor.model, max = s.sensor.max, step = s.sensor.step).to_string(),
            );
        }
        if let Some((x, y)) = s.dpi.stage_xy(s.dpi.stage) {
            kv_row(ui, t!("ov-dpi").to_string(), t!("ov-dpi-value", x = x, y = y, stage = s.dpi.stage).to_string());
        }
        if let Some(hz) = tables::rate_hz(s.rate.rate) {
            kv_row(ui, t!("ov-rate").to_string(), t!("ov-rate-value", hz = hz).to_string());
        }
        if !s.profiles.is_empty() {
            kv_row(
                ui,
                t!("ov-profile").to_string(),
                t!("ov-profile-value", active = s.profile_active, count = s.profiles.len()).to_string(),
            );
        }
        let bat = match s.battery {
            Some(p) => t!("ov-battery-value", pct = p).to_string(),
            None => t!("ov-battery-wired").to_string(),
        };
        kv_row(ui, t!("ov-battery").to_string(), bat);
    });

    ui.card().children(|ui| {
        heading_with_icon(ui, cpui::IconName::Mouse, t!("card-buttons-title").to_string());
        ui.separator();
        if s.buttons.is_empty() {
            note(
                ui,
                if s.connected { t!("buttons-none").to_string() } else { t!("buttons-empty").to_string() },
            );
        } else {
            let macros = macro_pairs(&s);
            let mut rows: Vec<(u8, String, String)> = s
                .buttons
                .iter()
                .map(|b| {
                    let label = if zh { tables::button_label_zh(b.id) } else { tables::button_label_en(b.id) };
                    let desc = crate::pages::buttons::function_description(b.code, &b.data, &macros, zh);
                    (b.id, label, desc)
                })
                .collect();
            rows.sort_by_key(|r| (r.0 != 1) as u8);
            ui.column().w_fill().gap(4).children(|ui| {
                for (id, label, desc) in rows {
                    ui.key(id, |ui| {
                        ui.row().w_fill().items_center().gap(12).px(10).py(6).rounded(6).bg_muted().children(|ui| {
                            ui.text(label).text_sm();
                            ui.spacer();
                            ui.text(desc).text_sm().muted();
                        });
                    });
                }
            });
        }
    });
}
