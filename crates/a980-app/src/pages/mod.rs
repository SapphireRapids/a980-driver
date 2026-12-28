//! 界面代码。每个页面一个模块，`ui.rs` 负责侧栏 / 顶栏 / 页面分发。

use cpui::t;
mod buttons;
mod diagnostics;
mod lighting;
mod macros;
mod overview;
mod performance;
mod profiles;
mod screen;
mod settings;

pub mod theme;

pub use theme::*;

use crate::state::{Page, UiState};
use cpui::{Color, IconName, Ui};

/// 9 个页面的导航项（顺序即侧栏顺序）
pub const PAGES: &[(Page, &str, IconName)] = &[
    (Page::Overview, "nav-overview", IconName::Home),
    (Page::Performance, "nav-performance", IconName::Zap),
    (Page::Buttons, "nav-buttons", IconName::Mouse),
    (Page::Macros, "nav-macros", IconName::Repeat),
    (Page::Lighting, "nav-lighting", IconName::Lightbulb),
    (Page::Screen, "nav-screen", IconName::Monitor),
    (Page::Profiles, "nav-profiles", IconName::Layers),
    (Page::Settings, "nav-settings", IconName::Settings),
    (Page::Diagnostics, "nav-diagnostics", IconName::Terminal),
];

/// 绘制整个主窗口
pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    // 先处理 worker 送来的事件（快照 / 通知）
    st.drain_worker(ui);

    // 页面切换后语言/主题即时生效
    st.apply_pending_ui(ui);

    // 关闭到托盘时直接隐藏并返回（隐藏后的这一帧不画任何东西）
    if st.hide_requested {
        st.hide_requested = false;
        st.hidden_to_tray = true;
        ui.hide_window();
        return;
    }

    let connected = st.snap.connected;

    ui.row().fill().children(|ui| {
        // 侧栏
        ui.column()
            .w(196)
            .h_fill()
            .p(10)
            .gap(2)
            .bg_muted()
            .children(|ui| {
                ui.row().w_fill().items_center().gap(8).p(4).children(|ui| {
                    let icon = ui.canvas(26, 26).paint(|p| {
                        let (w, h) = p.size();
                        let accent = p.theme().accent;
                        p.rounded(cpui::Rect::new(0.0, 0.0, w, h), 7.0, accent);
                        let fg = p.theme().accent_foreground;
                        p.rounded(cpui::Rect::new(w * 0.36, h * 0.16, w * 0.28, h * 0.5), 5.0, fg);
                        p.rect(cpui::Rect::new(w * 0.47, h * 0.22, w * 0.06, h * 0.14), accent);
                    });
                    let _ = icon;
                    ui.column().gap(0).children(|ui| {
                        ui.text(t!("app-name").to_string()).font_weight(cpui::FontWeight(600));
                        ui.text(if connected {
                            format!("A980 · {}", st.snap.fw)
                        } else {
                            "DAREU A980".to_string()
                        })
                        .text_sm()
                        .muted();
                    });
                });
                ui.separator();
                for (page, key, icon) in PAGES {
                    ui.sidebar_item(&mut st.page, *page, t!(*key)).icon(*icon);
                }
                ui.spacer();
                if !connected {
                    ui.badge(t!("status-disconnected")).warning();
                } else if !st.snap.verified_model {
                    ui.badge(t!("tip-unverified-model")).warning();
                } else {
                    ui.badge(format_args!("PID {:04X} · {}", a980_core::tg::PID_A980, "HID")).success();
                }
            });

        // 主区域：顶栏 + 内容
        ui.column().fill().children(|ui| {
            draw_topbar(ui, st);
            ui.separator();
            let remaining = ui.available_width();
            let _ = remaining;
            ui.scroll().fill().p(18).gap(12).children(|ui| match st.page {
                Page::Overview => overview::draw(ui, st),
                Page::Performance => performance::draw(ui, st),
                Page::Buttons => buttons::draw(ui, st),
                Page::Macros => macros::draw(ui, st),
                Page::Lighting => lighting::draw(ui, st),
                Page::Screen => screen::draw(ui, st),
                Page::Profiles => profiles::draw(ui, st),
                Page::Settings => settings::draw(ui, st),
                Page::Diagnostics => diagnostics::draw(ui, st),
            });
        });
    });

    draw_close_prompt(ui, st);
}

thread_local! {
    /// 对话框闭包里不能借 &mut UiState，用线程局部变量暂存「记住选择」勾选状态
    static REMEMBER: std::cell::RefCell<bool> = const { std::cell::RefCell::new(true) };
}

/// 「关闭窗口」提示：首次点 X 时询问最小化到托盘还是完全退出，可记住选择。
/// 必须在 draw() 里无条件声明（切页时对话框不能被清掉）。
fn draw_close_prompt(ui: &mut Ui<'_>, st: &mut UiState) {
    REMEMBER.with(|r| *r.borrow_mut() = st.close_remember);
    if st.close_prompt {
        st.close_prompt = false;
        ui.open_dialog("close-prompt");
    }
    // 用返回值把用户选择带出对话框闭包（闭包只拿到 &mut Ui，不借 st）
    let choice = ui
        .dialog("close-prompt")
        .title(t!("close-prompt-title").to_string())
        .children(|ui| -> Option<CloseChoice> {
            ui.text(t!("close-prompt-desc").to_string()).muted();
            let mut remember = REMEMBER.with(|r| *r.borrow());
            if ui.checkbox(&mut remember, t!("close-prompt-remember").to_string()).changed() {
                REMEMBER.with(|r| *r.borrow_mut() = remember);
            }
            let mut out: Option<CloseChoice> = None;
            ui.row().w_fill().justify_end().gap(8).children(|ui| {
                if ui.button(t!("close-prompt-tray").to_string()).primary().clicked() {
                    out = Some(CloseChoice::Tray);
                }
                if ui.button(t!("close-prompt-quit").to_string()).danger().outline().clicked() {
                    out = Some(CloseChoice::Quit);
                }
            });
            out
        })
        .flatten();
    let out = choice;
    if let Some(_c) = &out {
        // 用户点了按钮：把勾选状态同步回 state
        let r = REMEMBER.with(|r| *r.borrow());
        st.close_remember = r;
    }
    match out {
        Some(CloseChoice::Tray) => {
            ui.close_dialog("close-prompt");
            if st.close_remember {
                st.settings.close_action = "tray".into();
                st.save_settings();
            }
            st.hidden_to_tray = true;
            ui.hide_window();
        }
        Some(CloseChoice::Quit) => {
            ui.close_dialog("close-prompt");
            if st.close_remember {
                st.settings.close_action = "quit".into();
                st.save_settings();
            }
            st.exiting = true;
            ui.quit();
        }
        None => {}
    }
    if ui.dialog_dismissed("close-prompt") {
        // 按 Esc / 点空白：取消关闭，窗口保持打开
    }
}

enum CloseChoice {
    Tray,
    Quit,
}

fn draw_topbar(ui: &mut Ui<'_>, st: &mut UiState) {
    let page_label = match st.page {
        Page::Overview => t!("nav-overview"),
        Page::Performance => t!("nav-performance"),
        Page::Buttons => t!("nav-buttons"),
        Page::Macros => t!("nav-macros"),
        Page::Lighting => t!("nav-lighting"),
        Page::Screen => t!("nav-screen"),
        Page::Profiles => t!("nav-profiles"),
        Page::Settings => t!("nav-settings"),
        Page::Diagnostics => t!("nav-diagnostics"),
    };
    ui.row().w_fill().px(18).py(10).items_center().gap(10).children(|ui| {
        ui.heading(page_label);
        ui.spacer();
        // 状态胶囊
        let (dot, text) = if st.snap.connected {
            (Color::hex(0x16a34a), t!("status-connected", fw = st.snap.fw.clone()).to_string())
        } else {
            (Color::hex(0x9ca3af), t!("status-disconnected").to_string())
        };
        ui.row().items_center().gap(6).px(10).py(4).rounded_full().bg_surface().bordered().children(|ui| {
            ui.canvas(8, 8).paint(move |p| {
                p.rounded(cpui::Rect::new(0.0, 0.0, 8.0, 8.0), 4.0, dot);
            });
            ui.text(text).text_sm();
        });
        let conn_label = if st.snap.connected { t!("btn-disconnect") } else { t!("btn-connect") };
        if ui.button(conn_label).small().outline().clicked() {
            st.toggle_connect();
        }
        if ui.button(t!("btn-refresh")).small().icon(IconName::Refresh).clicked() {
            st.refresh();
        }
    });
}

/// 通用：一行里一个标题 + 右侧操作
pub fn section_title(ui: &mut Ui<'_>, title: impl Into<String>) {
    ui.heading(title.into());
}

/// 同心圆角矩形（卡片内的分组底板）
pub fn subcard(ui: &mut Ui<'_>, f: impl FnOnce(&mut Ui<'_>)) {
    ui.card().children(f);
}

/// 给按钮加个 tooltip 的语法糖
pub fn hint(text: impl Into<String>) -> String {
    text.into()
}
