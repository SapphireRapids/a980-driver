//! A980 驱动中心 —— 达尔优 A980 系列鼠标的 CPUI 控制中心（单文件用户态驱动软件）。
//!
//! 用法：
//!   a980-driver                  打开主窗口
//!   a980-driver --tray           启动时只驻留托盘（开机自启用），点击托盘图标打开窗口
//!   a980-driver --print-snapshot 不弹窗，连接设备读一遍并打印 JSON 快照（验收用）
//!   a980-driver --render-pages <dir> [--lang zh|en] [--dark]   离屏渲染 9 个页面 PNG（验收/截图用）
//!   a980-driver --set-autostart on|off   写入/删除开机自启注册表项
//!   a980-driver --write-icon <path>      写出程序图标 .ico（安装包/快捷方式用）
//!   a980-driver --version
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]


use a980_app::settings::Settings;
use a980_app::state::{mock_snapshot, Page, UiState};
use a980_app::worker;
use cpui::i18n::Translations;

const TRANSLATIONS_ZH: &str = include_str!("i18n/zh-CN.ftl");
const TRANSLATIONS_EN: &str = include_str!("i18n/en-US.ftl");

fn install_translations() {
    Translations::new()
        .add("zh-CN", TRANSLATIONS_ZH)
        .add("en-US", TRANSLATIONS_EN)
        .install();
}

fn main() -> Result<(), cpui::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value_of = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned());

    if has("--version") || has("-V") {
        println!("a980-driver {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if has("--help") || has("-h") {
        println!(
            "a980-driver {} — 达尔优 A980 系列驱动控制中心\n\
             \n\
               a980-driver                    打开主窗口\n\
               a980-driver --tray             只驻留托盘（开机自启用）\n\
               a980-driver --print-snapshot   连接设备并打印 JSON 快照\n\
               a980-driver --render-pages <dir> [--lang zh|en] [--dark] [--mock]   离屏渲染页面 PNG\n\
               a980-driver --set-autostart on|off\n\
               a980-driver --write-icon <file.ico>   写出程序图标（安装包用）\n\
               a980-driver --version",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }

    // ---- 不需要界面 / 不需要设备的前置操作 ----
    if let Some(which) = value_of("--set-autostart") {
        let on = matches!(which.as_str(), "on" | "1" | "true" | "enable");
        match a980_app::autostart::set(on) {
            Ok(()) => {
                println!("autostart {}", if on { "on" } else { "off" });
                return Ok(());
            }
            Err(e) => {
                eprintln!("set-autostart failed: {}", e);
                std::process::exit(1);
            }
        }
    }
    if let Some(path) = value_of("--write-icon") {
        if let Err(e) = write_icon(&path) {
            eprintln!("write-icon failed: {}", e);
            std::process::exit(1);
        }
        println!("wrote {}", path);
        return Ok(());
    }
    if has("--print-snapshot") {
        let _ = a980_app::autostart::registered_command();
        return print_snapshot();
    }
    if has("--render-pages") {
        let dir = value_of("--render-pages").unwrap_or_else(|| "out/screens".into());
        let lang = value_of("--lang").unwrap_or_else(|| "zh".into());
        let dark = has("--dark");
        if let Err(e) = render_pages(&dir, &lang, dark) {
            eprintln!("render-pages failed: {}", e);
            std::process::exit(1);
        }
        return Ok(());
    }

    // ---- 单实例（必须在任何窗口打开之前） ----
    let mut single: Option<cpui_desktop::SingleInstance> = None;
    match cpui_desktop::SingleInstance::acquire_with("Dareu.A980.Driver", args.clone()) {
        Ok(cpui_desktop::Acquired::Held(inst)) => single = Some(inst),
        Ok(cpui_desktop::Acquired::Forwarded) => return Ok(()),
        Err(_) => { /* 无单实例也不影响使用 */ }
    }

    install_translations();
    let settings = Settings::load();
    let tray_only = has("--tray");

    let handle = worker::spawn(false);
    let mut app = UiState::new(settings, handle);
    app.single = single;
    app.started_in_tray = tray_only;

    let options = UiState::options();
    if tray_only {
        // 无窗口启动，只驻留托盘；点击托盘图标/菜单再打开主窗口
        let mut hidden_options = options.clone();
        hidden_options.visible = false;
        cpui::run_in_background(hidden_options, app)
    } else {
        cpui::run(options, app)
    }
}

/// --print-snapshot：直接用协议核连一次设备，打印快照 JSON（不改任何设置）
fn print_snapshot() -> Result<(), cpui::Error> {
    let mut log = Vec::new();
    match a980_core::hid::try_connect(&mut log, a980_core::hid::load_last_path()) {
        Ok(m) => {
            a980_core::hid::save_last_path(&m.path);
            let snap = a980_core::proto::read_all(&m.tg(), &m.tag, m.pid, &mut log);
            println!("{}", serde_json::to_string(&snap).unwrap_or_default());
            Ok(())
        }
        Err(e) => {
            let snap = a980_core::model::Snapshot {
                connected: false,
                problem: Some(e),
                log,
                ..Default::default()
            };
            println!("{}", serde_json::to_string(&snap).unwrap_or_default());
            Ok(())
        }
    }
}

/// --render-pages：用 cpui 的 Offscreen 离屏渲染 9 个页面到 PNG（验收截图）
fn render_pages(dir: &str, lang: &str, dark: bool) -> Result<(), String> {
    install_translations();
    let tag: &'static str = if lang.eq_ignore_ascii_case("en") { "en-US" } else { "zh-CN" };
    let dir = std::path::Path::new(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;

    let pages: [(Page, &str); 9] = [
        (Page::Overview, "01-overview"),
        (Page::Performance, "02-performance"),
        (Page::Buttons, "03-buttons"),
        (Page::Macros, "04-macros"),
        (Page::Lighting, "05-lighting"),
        (Page::Screen, "06-screen"),
        (Page::Profiles, "07-profiles"),
        (Page::Settings, "08-settings"),
        (Page::Diagnostics, "09-diagnostics"),
    ];

    let theme = if dark {
        cpui::Theme::dark().with_accent(cpui::Color::hex(0x3b82f6)).with_base_color(cpui::BaseColor::Zinc)
    } else {
        cpui::Theme::light().with_accent(cpui::Color::hex(0x2563eb)).with_base_color(cpui::BaseColor::Zinc)
    };
    let locale = if tag == "zh-CN" { cpui::Locale::zh_cn() } else { cpui::Locale::en() };
    let mut ctx = cpui::Context::new(theme);
    ctx.set_locale(locale);
    ctx.set_appearance(if dark { cpui::Appearance::Dark } else { cpui::Appearance::Light });

    for (page, name) in pages {
        cpui::i18n::set_language(tag);
        let mut app = UiState::mock_for_render(tag, dark);
        app.page = page;
        let mut target = cpui::Offscreen::new(1040.0, 700.0, 1.0).map_err(|e| e.to_string())?;
        // 渲染两帧：第一帧建立布局/初始化草稿，第二帧内容稳定
        ctx.frame(&mut target, &mut app);
        target.invalidate();
        ctx.frame(&mut target, &mut app);
        let snap = target.snapshot();
        let (w, h) = (snap.width, snap.height);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for px in &snap.pixels {
            // 快照像素格式 0xAARRGGBB
            rgba.push(((px >> 16) & 0xff) as u8);
            rgba.push(((px >> 8) & 0xff) as u8);
            rgba.push((px & 0xff) as u8);
            rgba.push(((px >> 24) & 0xff) as u8);
        }
        save_rgba(dir, name, dark, w, h, rgba)?;
    }

    // 额外一帧：关闭提示弹窗（Overview 页上打开 close-prompt 对话框）
    cpui::i18n::set_language(tag);
    let mut app = UiState::mock_for_render(tag, dark);
    app.page = Page::Overview;
    app.close_prompt = true;
    let mut target = cpui::Offscreen::new(1040.0, 700.0, 1.0).map_err(|e| e.to_string())?;
    // 对话框淡入是按时间推进的：多跑几帧并间隔 20ms 让动画走完
    for _ in 0..20 {
        ctx.frame(&mut target, &mut app);
        target.invalidate();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let snap = target.snapshot();
    let (w, h) = (snap.width, snap.height);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for px in &snap.pixels {
        rgba.push(((px >> 16) & 0xff) as u8);
        rgba.push(((px >> 8) & 0xff) as u8);
        rgba.push((px & 0xff) as u8);
        rgba.push(((px >> 24) & 0xff) as u8);
    }
    save_rgba(dir, "10-close-prompt", dark, w, h, rgba)?;
    Ok(())
}

fn save_rgba(dir: &std::path::Path, name: &str, dark: bool, w: u32, h: u32, rgba: Vec<u8>) -> Result<(), String> {
    let img = image::RgbaImage::from_raw(w, h, rgba).ok_or_else(|| "RgbaImage 创建失败".to_string())?;
    let out = dir.join(format!("{}-{}.png", name, if dark { "dark" } else { "light" }));
    img.save(&out).map_err(|e| e.to_string())?;
    println!("rendered {} ({}x{})", out.display(), w, h);
    Ok(())
}

/// --write-icon：把程序内生成的图标写成单条目 PNG-compressed ICO
fn write_icon(path: &str) -> Result<(), String> {
    let bmp = a980_app::assets::app_icon();
    let (w, h) = bmp.size();
    let rgba = bmp.rgba().to_vec();
    let img = image::RgbaImage::from_raw(w, h, rgba).ok_or_else(|| "RgbaImage 创建失败".to_string())?;
    let mut png = Vec::new();
    let enc = image::codecs::png::PngEncoder::new(&mut png);
    image::ImageEncoder::write_image(enc, img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;

    // ICO: ICONDIR (6 bytes) + ICONDIRENTRY (16 bytes) + PNG data
    let mut ico = Vec::with_capacity(6 + 16 + png.len());
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    ico.extend_from_slice(&1u16.to_le_bytes()); // count
    ico.push(if w >= 256 { 0 } else { w as u8 });
    ico.push(if h >= 256 { 0 } else { h as u8 });
    ico.push(0); // palette
    ico.push(0); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
    ico.extend_from_slice(&(6u32 + 16).to_le_bytes()); // offset
    ico.extend_from_slice(&png);
    std::fs::write(path, ico).map_err(|e| e.to_string())
}

// 让编译器知道 mock_snapshot 的用途（验收/测试）
#[allow(dead_code)]
fn _mock_keep() -> a980_core::model::Snapshot {
    mock_snapshot()
}
