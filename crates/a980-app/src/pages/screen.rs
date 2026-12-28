//! 屏幕页：LCD 语言（已验证）、LCD 亮度（固件 1.2.1 不支持，实验性）、TFT 屏幕图片/GIF（协议未确认）。

use cpui::t;
use super::theme::*;
use crate::state::UiState;
use crate::worker::{ExperimentalCmd, WriteCmd};
use cpui::{FileDialog, IconName, Ui};

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let s = st.snap.clone();
    let zh = st.lang_tag.starts_with("zh");
    let connected = s.connected;
    if !connected {
        ui.alert(t!("tip-disconnected-hint")).warning();
    }

    // ---------- 屏幕语言 ----------
    ui.card().children(|ui| {
        heading_with_icon(ui, IconName::Globe, t!("screen-lang-title").to_string());
        let cur = s.lcd_lang;
        let mut sel: u8 = cur.unwrap_or(255);
        let changed = ui
            .segmented(&mut sel)
            .aria_label(t!("screen-lang-title").to_string())
            .children(|g| {
                g.item(0u8, t!("screen-lang-zh").to_string());
                g.item(1u8, t!("screen-lang-en").to_string());
            });
        if changed && sel != 255 && Some(sel) != cur && connected {
            st.write(WriteCmd::SetLcdLang { lang: sel });
        }
        if cur.is_none() && connected {
            note(ui, if zh { "固件没有回报屏幕语言（可能不支持）" } else { "The firmware did not report the screen language (may be unsupported)" });
        }
    });

    // ---------- 屏幕亮度 ----------
    ui.card().children(|ui| {
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            heading_with_icon(ui, IconName::Sun, t!("screen-bright-title").to_string());
            experimental_badge(ui);
        });
        if s.lcd_bright.is_none() {
            warn(ui, t!("screen-bright-unsupported").to_string());
        }
        let mut b = s.lcd_bright.unwrap_or(3) as u32;
        let allow = st.settings.allow_experimental && connected;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            let _sl = ui.slider(&mut b, 1..=5).w_fill().disabled(!allow).changed();
            ui.text(format!("{}", b)).w(24);
            if ui.button(t!("screen-bright-try")).small().outline().disabled(!allow).clicked() {
                st.experimental(ExperimentalCmd::SetLcdBright { bright: b as u8 });
            }
        });
        if !st.settings.allow_experimental {
            note(ui, t!("macro-experimental-off").to_string());
        }
    });

    // ---------- 屏幕图片 / 动图 ----------
    ui.card().children(|ui| {
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            heading_with_icon(ui, IconName::Image, t!("screen-image-title").to_string());
            experimental_badge(ui);
        });
        note(ui, t!("screen-image-desc").to_string());
        ui.separator();
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            if ui.button(t!("screen-image-choose")).outline().icon(IconName::FolderOpen).clicked() {
                ui.show_file_dialog(
                    "screen-image-pick",
                    FileDialog::open_file()
                        .title(t!("screen-image-choose").to_string())
                        .filter(if zh { "图片" } else { "Images" }, &["png", "jpg", "jpeg", "gif", "bmp", "webp"]),
                );
            }
            let label = match &st.screen_state.image_path {
                Some(p) => std::path::Path::new(p)
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.clone()),
                None => t!("screen-image-none").to_string(),
            };
            ui.text(label).muted();
            ui.spacer();
            match st.screen_state.image_size {
                Some((w, h)) => ui.badge(format_args!("{}×{}", w, h)),
                None => ui.badge("—"),
            };
        });
        if let Some(p) = ui.file_dialog_result("screen-image-pick").map(|p| p.to_vec()) {
            if let Some(path) = p.first() {
                let path_str = path.display().to_string();
                match load_preview(path) {
                    Ok((bmp, size)) => {
                        st.screen_state.image_path = Some(path_str);
                        st.screen_state.image_size = Some(size);
                        st.screen_state.preview = Some(bmp);
                    }
                    Err(e) => st.toast(format!("无法读取图片：{}", e), false),
                }
            }
        }
        // 适应方式
        let mut fit = st.screen_state.fit;
        let changed = ui
            .segmented(&mut fit)
            .aria_label(t!("screen-image-fit").to_string())
            .children(|g| {
                g.item(0u8, t!("screen-fit-contain").to_string());
                g.item(1u8, t!("screen-fit-cover").to_string());
            });
        if changed {
            st.screen_state.fit = fit;
        }
        // 预览
        if let Some(bmp) = st.screen_state.preview.clone() {
            ui.column().w_fill().items_center().children(|ui| {
                let _bg = ui.canvas(160, 160).paint(move |p| {
                    let (w, h) = p.size();
                    let t = *p.theme();
                    p.rounded(cpui::Rect::new(0.0, 0.0, w, h), 12.0, t.muted);
                });
                ui.spacer();
                // 实际图片显示（Canvas 里不能直接画 Bitmap，用 ui.image 叠在上面）
                let preview = bmp.clone();
                ui.image(&preview).size(136, 136);
            });
        }
        ui.separator();
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            note(ui, t!("screen-image-experimental").to_string());
            ui.spacer();
            if ui.button(t!("screen-image-upload")).primary().disabled(true).clicked() {}
        });
    });
}

fn load_preview(path: &std::path::Path) -> Result<(cpui::Bitmap, (u32, u32)), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = img.dimensions();
    // 缩到 ≤96px 的缩略图，避免占用过多内存
    let thumb = image::DynamicImage::ImageRgba8(img).thumbnail(96, 96).to_rgba8();
    let (tw, th) = thumb.dimensions();
    let raw = thumb.into_raw();
    let bmp = cpui::Bitmap::from_rgba(tw, th, raw).ok_or("Bitmap 创建失败")?;
    Ok((bmp, (w, h)))
}
