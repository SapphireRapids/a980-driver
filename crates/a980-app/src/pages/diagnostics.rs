//! 诊断页：运行日志（虚拟化列表）、接口信息、重新扫描接口。

use cpui::t;
use super::theme::*;
use crate::state::{data_dir_text, UiState};
use crate::worker::WorkerCmd;
use cpui::{IconName, Ui};

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let log: Vec<String> = st.snap.log.clone();
    let iface = if st.snap.interface.is_empty() { "—".to_string() } else { st.snap.interface.clone() };

    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Terminal, t!("diag-interface-title").to_string());
        note(ui, t!("diag-interface-desc", iface = iface.clone()).to_string());
        let model_line = if st.snap.connected {
            if st.snap.verified_model {
                t!("diag-model-verified").to_string()
            } else {
                t!("diag-model-unverified", pid = format!("{:04X}", st.snap.pid)).to_string()
            }
        } else {
            t!("diag-model-disconnected").to_string()
        };
        note(ui, model_line);
        note(ui, format!("{}：{}", t!("diag-storage"), data_dir_text()));
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            if ui.button(t!("diag-scan")).outline().icon(IconName::Sync).clicked() {
                st.send(WorkerCmd::ForgetInterface);
            }
            ui.spacer();
            if ui.button(t!("btn-copy-log")).outline().icon(IconName::Copy).disabled(log.is_empty()).clicked() {
                ui.copy_text(log.join("\n"));
                st.toast(t!("common-copy-done").to_string(), true);
            }
        });
        note(ui, t!("diag-scan-hint").to_string());
    });

    ui.card().children(|ui| {
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            heading_with_icon(ui, IconName::List, t!("diag-log-title").to_string());
            ui.badge(format_args!("{}", log.len()));
        });
        ui.separator();
        if log.is_empty() {
            note(ui, t!("diag-log-empty").to_string());
        } else {
            let h = ui.available_width();
            let _ = h;
            ui.list(log.len()).row_height(24).fill().h(360).show(|ui, i| {
                let line = &log[i];
                ui.text(line.clone()).mono().text_sm();
            });
        }
    });
}
