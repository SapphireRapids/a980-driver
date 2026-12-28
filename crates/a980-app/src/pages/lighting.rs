//! 灯效页：灯区选择、灯效、速度、亮度、颜色列表、应用（作用于当前配置档）。

use cpui::t;
use super::theme::*;
use crate::state::{ensure_lighting_draft, UiState};
use crate::worker::WriteCmd;
use a980_core::tables;
use cpui::Ui;

pub fn effect_label(id: u8, zh: bool) -> String {
    if zh {
        match tables::effect_name_zh(id) {
            Some(n) => {
                // 用 i18n 文案（有对应 key 的用 key，没有的回退中文）
                match id {
                    0 => t!("led-effect-off").to_string(),
                    1 => t!("led-effect-static").to_string(),
                    2 => t!("led-effect-breathing").to_string(),
                    3 => t!("led-effect-neon").to_string(),
                    4 => t!("led-effect-reactive").to_string(),
                    5 => t!("led-effect-wave").to_string(),
                    6 => t!("led-effect-raindrop").to_string(),
                    7 => t!("led-effect-gather").to_string(),
                    8 => t!("led-effect-ripple").to_string(),
                    9 => t!("led-effect-marquee").to_string(),
                    10 => t!("led-effect-rotate").to_string(),
                    11 => t!("led-effect-starlight").to_string(),
                    12 => t!("led-effect-warmup").to_string(),
                    19 => t!("led-effect-lap").to_string(),
                    20 => t!("led-effect-rainbow").to_string(),
                    21 => t!("led-effect-lightwave").to_string(),
                    22 => t!("led-effect-steady").to_string(),
                    23 => t!("led-effect-startup").to_string(),
                    24 => t!("led-effect-zone-reactive").to_string(),
                    25 => t!("led-effect-linear-reactive").to_string(),
                    26 => t!("led-effect-waterfall").to_string(),
                    27 => t!("led-effect-scan").to_string(),
                    28 => t!("led-effect-heartbeat").to_string(),
                    29 => t!("led-effect-flowing").to_string(),
                    30 => t!("led-effect-moonlight").to_string(),
                    31 => t!("led-effect-starlight-breathing").to_string(),
                    _ => n.to_string(),
                }
            }
            None => t!("led-effect-unknown", id = id).to_string(),
        }
    } else {
        match tables::effect_name_en(id) {
            Some(n) => match id {
                0 => t!("led-effect-off").to_string(),
                1 => t!("led-effect-static").to_string(),
                2 => t!("led-effect-breathing").to_string(),
                3 => t!("led-effect-neon").to_string(),
                4 => t!("led-effect-reactive").to_string(),
                5 => t!("led-effect-wave").to_string(),
                6 => t!("led-effect-raindrop").to_string(),
                7 => t!("led-effect-gather").to_string(),
                8 => t!("led-effect-ripple").to_string(),
                9 => t!("led-effect-marquee").to_string(),
                10 => t!("led-effect-rotate").to_string(),
                11 => t!("led-effect-starlight").to_string(),
                12 => t!("led-effect-warmup").to_string(),
                19 => t!("led-effect-lap").to_string(),
                20 => t!("led-effect-rainbow").to_string(),
                21 => t!("led-effect-lightwave").to_string(),
                22 => t!("led-effect-steady").to_string(),
                23 => t!("led-effect-startup").to_string(),
                24 => t!("led-effect-zone-reactive").to_string(),
                25 => t!("led-effect-linear-reactive").to_string(),
                26 => t!("led-effect-waterfall").to_string(),
                27 => t!("led-effect-scan").to_string(),
                28 => t!("led-effect-heartbeat").to_string(),
                29 => t!("led-effect-flowing").to_string(),
                30 => t!("led-effect-moonlight").to_string(),
                31 => t!("led-effect-starlight-breathing").to_string(),
                _ => n.to_string(),
            },
            None => t!("led-effect-unknown", id = id).to_string(),
        }
    }
}

pub fn draw(ui: &mut Ui<'_>, st: &mut UiState) {
    let s = st.snap.clone();
    let zh = st.lang_tag.starts_with("zh");
    if !s.connected {
        ui.alert(t!("tip-disconnected-hint")).warning();
    }
    if s.leds.is_empty() {
        ui.card().children(|ui| {
            heading_with_icon(ui, cpui::IconName::Lightbulb, t!("led-title").to_string());
            note(ui, if s.connected { t!("led-zone-none").to_string() } else { t!("buttons-empty").to_string() });
        });
        return;
    }
    ensure_lighting_draft(st);

    // 重新初始化草稿的条件：zone 无效 或 刚从设备读到（用户切档后）
    let zone_valid = s.leds.iter().any(|l| l.id == st.lighting.zone);
    if !zone_valid || !st.lighting.initialized {
        ensure_lighting_draft(st);
    }
    // 如果设备端灯效/亮度与草稿完全一致（说明上一次写入成功），不做特殊处理；
    // 用户切换灯区时从该灯区快照重置草稿
    let cur_led = s.leds.iter().find(|l| l.id == st.lighting.zone).cloned();
    let Some(cur_led) = cur_led else { return };

    let mut new_zone: Option<u8> = None;

    ui.card().children(|ui| {
        heading_with_icon(ui, cpui::IconName::Lightbulb, t!("led-title").to_string());
        ui.separator();
        // 灯区芯片
        ui.row().w_fill().items_center().gap(6).children(|ui| {
            for l in &s.leds {
                let on = l.id == st.lighting.zone;
                let btn = ui.button(t!("led-zone", id = l.id).to_string()).small();
                let btn = if on { btn.primary() } else { btn.outline() };
                if btn.clicked() {
                    new_zone = Some(l.id);
                }
            }
        });
        note(ui, t!("led-effect-title").to_string());
        // 灯效 chips
        let eff_list: Vec<u8> = if cur_led.effects.is_empty() {
            tables::DEFAULT_EFFECTS.to_vec()
        } else {
            cur_led.effects.clone()
        };
        ui.flow().w_fill().gap(6).children(|ui| {
            for e in &eff_list {
                let on = *e == st.lighting.effect;
                let label = effect_label(*e, zh);
                let btn = ui.button(label).small();
                let btn = if on { btn.primary() } else { btn.outline() };
                if btn.clicked() {
                    st.lighting.effect = *e;
                    st.lighting.flag = cur_led.effect.flag;
                }
            }
        });

        // 速度 1..5
        let mut speed = st.lighting.speed.clamp(1, 5) as u32;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            ui.text(t!("led-speed").to_string()).muted().w(80);
            if ui.slider(&mut speed, 1..=5).w_fill().changed() {
                st.lighting.speed = speed as u8;
            }
            ui.text(format_args!("{}", speed)).w(28).text_align(cpui::Align::End);
        });

        // 亮度 0..255
        let mut bright = st.lighting.bright as u32;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            ui.text(t!("led-bright").to_string()).muted().w(80);
            if ui.slider(&mut bright, 0..=255).step(5).w_fill().changed() {
                st.lighting.bright = bright as u8;
            }
            let pct = ((bright as f32 / 255.0) * 100.0).round() as u32;
            ui.text(t!("led-bright-pct", pct = pct).to_string()).w(48).text_align(cpui::Align::End);
        });

        // 颜色列表
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            ui.text(t!("led-colors").to_string()).muted();
            ui.spacer();
            if st.lighting.colors.len() < 7 && ui.button(t!("led-add-color")).small().outline().clicked() {
                st.lighting.colors.push([255, 255, 255]);
            }
        });
        {
            let mut del: Option<usize> = None;
            ui.flow().w_fill().gap(8).children(|ui| {
                for (i, c) in st.lighting.colors.iter_mut().enumerate() {
                    ui.key(i, |ui| {
                        ui.row().items_center().gap(4).children(|ui| {
                            let mut color = cpui::Color { r: c[0] as f32 / 255.0, g: c[1] as f32 / 255.0, b: c[2] as f32 / 255.0, a: 1.0 };
                            ui.color_picker(&mut color);
                            if color.r != c[0] as f32 / 255.0 || color.g != c[1] as f32 / 255.0 || color.b != c[2] as f32 / 255.0 {
                                *c = to_rgb(color);
                            }
                            if ui.button("×").small().ghost().tooltip(t!("macro-delete-step").to_string()).clicked() {
                                del = Some(i);
                            }
                        });
                    });
                }
            });
            if let Some(i) = del {
                st.lighting.colors.remove(i);
            }
        }
        ui.separator();
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            let pct = ((cur_led.bright as f32 / 255.0) * 100.0).round() as u32;
            note(
                ui,
                t!(
                    "led-device-current",
                    effect = effect_label(cur_led.effect.effect, zh),
                    pct = pct
                )
                .to_string(),
            );
            ui.spacer();
            if ui.button(t!("led-apply")).primary().disabled(!s.connected).clicked() {
                let d = &st.lighting;
                let ef = a980_core::model::LedEffect {
                    effect: d.effect,
                    flag: d.flag,
                    speed: d.speed,
                    colors: d.colors.clone(),
                };
                let ef_cur = a980_core::model::LedEffect {
                    effect: cur_led.effect.effect,
                    flag: cur_led.effect.flag,
                    speed: cur_led.effect.speed,
                    colors: cur_led.effect.colors.clone(),
                };
                if ef != ef_cur {
                    let d = st.lighting.clone();
                    st.write(WriteCmd::SetLedEffect {
                        region: d.zone,
                        effect: d.effect,
                        flag: d.flag,
                        speed: d.speed,
                        colors: d.colors,
                    });
                }
                if st.lighting.bright != cur_led.bright {
                    let d = st.lighting.clone();
                    st.write(WriteCmd::SetLedBright { region: d.zone, bright: d.bright });
                }
            }
        });
    });

    if let Some(z) = new_zone {
        if let Some(l) = s.leds.iter().find(|l| l.id == z) {
            st.lighting = crate::state::LightingDraft {
                zone: l.id,
                effect: l.effect.effect,
                flag: l.effect.flag,
                speed: l.effect.speed,
                bright: l.bright,
                colors: l.effect.colors.clone(),
                initialized: true,
            };
        }
    }
}
