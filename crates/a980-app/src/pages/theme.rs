//! 页面共用的小工具：颜色、段落、键值行、实验性徽标。

use cpui::t;
use cpui::{Color, IconName, Ui};

pub fn rgb(c: [u8; 3]) -> Color {
    Color { r: c[0] as f32 / 255.0, g: c[1] as f32 / 255.0, b: c[2] as f32 / 255.0, a: 1.0 }
}

pub fn to_rgb(c: Color) -> [u8; 3] {
    [
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

pub fn hex_of(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// 小号说明文字
pub fn note(ui: &mut Ui<'_>, text: impl Into<String>) {
    ui.text(text.into()).text_sm().muted();
}

/// 带危险提示的警告条
pub fn warn(ui: &mut Ui<'_>, text: impl Into<String>) {
    ui.alert(text.into()).warning();
}

/// 「实验性」小徽标
pub fn experimental_badge(ui: &mut Ui<'_>) {
    ui.badge(t!("common-experimental")).warning();
}

/// 一行：左侧标题 / 右侧值
pub fn kv_row(ui: &mut Ui<'_>, left: impl Into<String>, right: impl Into<String>) {
    ui.row().w_fill().items_center().gap(12).children(|ui| {
        ui.text(left.into()).muted();
        ui.spacer();
        ui.text(right.into());
    });
}

/// 一行里放一个图标 + 文本的标题
pub fn heading_with_icon(ui: &mut Ui<'_>, icon: IconName, text: impl Into<String>) {
    ui.row().items_center().gap(8).children(|ui| {
        ui.icon(icon).size(16);
        ui.heading(text.into());
    });
}

/// 一个空状态提示
pub fn empty_state(ui: &mut Ui<'_>, title: impl Into<String>) {
    ui.empty(title.into());
}

/// 色块
pub fn swatch(ui: &mut Ui<'_>, c: [u8; 3], size: f32) -> cpui::Response {
    ui.canvas(size, size).paint(move |p| {
        p.rounded(cpui::Rect::new(0.0, 0.0, size, size), 4.0, rgb(c));
    })
}
