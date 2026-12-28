//! 设置页：外观、语言、开机自启、关闭到托盘、通知、实验性写入、恢复出厂、关于。

use cpui::t;
use super::theme::*;
use crate::state::UiState;
use crate::worker::WriteCmd;
use cpui::{Appearance, IconName, Ui};

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let s = st.snap.clone();

    // ---------- 外观 ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Palette, t!("settings-appearance").to_string());
        let mut sel: u8 = match st.settings.appearance.as_str() {
            "light" => 1,
            "dark" => 2,
            _ => 0,
        };
        let changed = ui
            .segmented(&mut sel)
            .w_fill()
            .aria_label(t!("settings-appearance").to_string())
            .children(|g| {
                g.item(0u8, t!("settings-appearance-system").to_string());
                g.item(1u8, t!("settings-appearance-light").to_string());
                g.item(2u8, t!("settings-appearance-dark").to_string());
            });
        if changed {
            st.settings.appearance = match sel {
                1 => "light".into(),
                2 => "dark".into(),
                _ => "system".into(),
            };
            ui.set_appearance(match sel {
                1 => Appearance::Light,
                2 => Appearance::Dark,
                _ => Appearance::System,
            });
            st.save_settings();
        }
    });

    // ---------- 语言 ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Globe, t!("settings-language").to_string());
        let mut sel: u8 = match st.settings.language.as_str() {
            "zh-CN" => 1,
            "en-US" => 2,
            _ => 0,
        };
        let changed = ui
            .segmented(&mut sel)
            .w_fill()
            .aria_label(t!("settings-language").to_string())
            .children(|g| {
                g.item(0u8, t!("settings-language-system").to_string());
                g.item(1u8, t!("settings-language-zh").to_string());
                g.item(2u8, t!("settings-language-en").to_string());
            });
        if changed {
            st.settings.language = match sel {
                1 => "zh-CN".into(),
                2 => "en-US".into(),
                _ => "system".into(),
            };
            st.save_settings();
        }
    });

    // ---------- 系统集成 ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Settings, t!("settings-system").to_string());
        // 开机自启
        let mut auto = st.settings.autostart;
        if ui.switch(&mut auto, t!("settings-autostart").to_string()).changed() {
            match crate::autostart::set(auto) {
                Ok(()) => {
                    st.settings.autostart = auto;
                    st.save_settings();
                    st.toast(
                        if auto { t!("common-autostart-on").to_string() } else { t!("common-autostart-off").to_string() },
                        true,
                    );
                }
                Err(e) => {
                    st.toast(t!("common-autostart-fail", reason = e).to_string(), false);
                }
            }
        }
        // 点关闭按钮时的行为：每次询问 / 最小化到托盘 / 完全退出
        ui.text(t!("settings-close-action").to_string()).muted();
        let mut sel: u8 = match st.settings.close_action.as_str() {
            "tray" => 1,
            "quit" => 2,
            _ => 0,
        };
        let changed = ui
            .segmented(&mut sel)
            .w_fill()
            .aria_label(t!("settings-close-action").to_string())
            .children(|g| {
                g.item(0u8, t!("settings-close-ask").to_string());
                g.item(1u8, t!("settings-close-tray").to_string());
                g.item(2u8, t!("settings-close-quit").to_string());
            });
        if changed {
            st.settings.close_action = match sel {
                1 => "tray".into(),
                2 => "quit".into(),
                _ => "ask".into(),
            };
            st.save_settings();
        }
        // 通知
        let mut notify = st.settings.notifications;
        if ui.switch(&mut notify, t!("settings-notify").to_string()).changed() {
            st.settings.notifications = notify;
            st.save_settings();
        }
    });

    // ---------- 实验性写入 ----------
    ui.card().children(|ui| {
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            heading_with_icon(ui, IconName::Flask, t!("settings-experimental").to_string());
            experimental_badge(ui);
        });
        note(ui, t!("settings-experimental-desc").to_string());
        let mut allow = st.settings.allow_experimental;
        let sw = ui.switch(&mut allow, t!("settings-experimental").to_string());
        if sw.changed() {
            if allow {
                ui.open_dialog("experimental-confirm");
                // 开关先弹回，确认后再真正打开
                st.pending_experimental = true;
            } else {
                st.settings.allow_experimental = false;
                st.save_settings();
            }
        }
    });

    // ---------- 设备 ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Usb, t!("settings-device").to_string());
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            if ui.button(t!("btn-forget-interface")).outline().icon(IconName::Sync).clicked() {
                st.send(crate::worker::WorkerCmd::ForgetInterface);
                st.toast(t!("common-forget-done").to_string(), true);
            }
            ui.spacer();
            if ui.button(t!("btn-factory-reset")).danger().outline().icon(IconName::Warning).disabled(!s.connected).clicked() {
                ui.open_dialog("factory-confirm");
            }
        });
        note(ui, t!("settings-storage").to_string());
    });

    // ---------- 关于 ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Info, t!("settings-about").to_string());
        note(ui, t!("settings-about-desc").to_string());
        note(ui, t!("settings-version", v = env!("CARGO_PKG_VERSION")).to_string());
    });

    // ---------- 确认框 ----------
    let exp_ok = ui
        .alert_dialog("experimental-confirm", t!("settings-experimental-confirm-title").to_string())
        .description(t!("settings-experimental-confirm-desc").to_string())
        .confirm(t!("common-confirm").to_string())
        .cancel(t!("common-cancel").to_string())
        .confirmed();
    if exp_ok {
        st.settings.allow_experimental = true;
        st.pending_experimental = false;
        st.save_settings();
    } else if !ui.is_dialog_open("experimental-confirm") {
        st.pending_experimental = false;
    }
    let factory_ok = ui
        .alert_dialog("factory-confirm", t!("common-factory-confirm-title").to_string())
        .description(t!("common-factory-confirm-desc").to_string())
        .confirm(t!("btn-factory-reset").to_string())
        .cancel(t!("common-cancel").to_string())
        .danger()
        .confirmed();
    if factory_ok {
        st.write(WriteCmd::FactoryReset);
    }
}
