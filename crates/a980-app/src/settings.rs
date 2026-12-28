//! 应用设置：%APPDATA%\a980-driver\settings.json

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 点击窗口关闭按钮时的行为
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloseAction {
    /// 每次都弹窗询问
    Ask,
    /// 最小化到托盘
    Tray,
    /// 完全退出
    Quit,
}

impl CloseAction {
    pub fn as_str(self) -> &'static str {
        match self {
            CloseAction::Ask => "ask",
            CloseAction::Tray => "tray",
            CloseAction::Quit => "quit",
        }
    }

    pub fn parse(s: &str) -> CloseAction {
        match s {
            "tray" => CloseAction::Tray,
            "quit" => CloseAction::Quit,
            _ => CloseAction::Ask,
        }
    }
}

/// close_requested 的判定结果
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloseDecision {
    /// 直接关闭窗口（没有托盘可用时也走这里）
    Close,
    /// 隐藏到托盘、不退出
    HideToTray,
    /// 弹窗询问
    ShowPrompt,
}

/// 纯函数：根据设置与运行状态决定点击关闭按钮该做什么
pub fn decide(action: CloseAction, tray_available: bool, exiting: bool) -> CloseDecision {
    if exiting || !tray_available {
        return CloseDecision::Close;
    }
    match action {
        CloseAction::Ask => CloseDecision::ShowPrompt,
        CloseAction::Tray => CloseDecision::HideToTray,
        CloseAction::Quit => CloseDecision::Close,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    /// "system" | "light" | "dark"
    #[serde(default = "def_appearance")]
    pub appearance: String,
    /// "system" | "zh-CN" | "en-US"
    #[serde(default = "def_language")]
    pub language: String,
    #[serde(default)]
    pub autostart: bool,
    /// "ask" | "tray" | "quit"
    #[serde(default = "def_close_action")]
    pub close_action: String,
    #[serde(default = "def_true")]
    pub notifications: bool,
    #[serde(default)]
    pub allow_experimental: bool,
}

fn def_appearance() -> String {
    "system".into()
}
fn def_language() -> String {
    "system".into()
}
fn def_close_action() -> String {
    "ask".into()
}
fn def_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            appearance: def_appearance(),
            language: def_language(),
            autostart: false,
            close_action: def_close_action(),
            notifications: true,
            allow_experimental: false,
        }
    }
}

impl Settings {
    pub fn close_action(&self) -> CloseAction {
        CloseAction::parse(&self.close_action)
    }
}

pub fn settings_path() -> Option<PathBuf> {
    let dir = std::env::var("APPDATA").ok()?;
    Some(PathBuf::from(dir).join("a980-driver").join("settings.json"))
}

impl Settings {
    pub fn load() -> Settings {
        let Some(p) = settings_path() else {
            return Settings::default();
        };
        let Ok(s) = std::fs::read_to_string(p) else {
            return Settings::default();
        };
        serde_json::from_str(&s).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let p = settings_path().ok_or("找不到 APPDATA")?;
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let js = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&p, js).map_err(|e| e.to_string())
    }

    /// 解析最终生效的界面语言标签（"zh-CN" 或 "en-US"）
    pub fn effective_language(&self) -> &'static str {
        match self.language.as_str() {
            "zh-CN" => "zh-CN",
            "en-US" => "en-US",
            _ => system_language(),
        }
    }
}

/// 跟随系统：第一个偏好语言以 zh 开头就是简体中文，否则英文
pub fn system_language() -> &'static str {
    let langs = cpui::preferred_languages();
    match langs.first() {
        Some(tag) if tag.to_ascii_lowercase().starts_with("zh") => "zh-CN",
        _ => "en-US",
    }
}

/// 当前文案语言是否为中文（用于非 i18n 的表格名称）
pub fn is_zh(tag: &str) -> bool {
    tag.starts_with("zh")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let s = Settings::default();
        assert_eq!(s.appearance, "system");
        assert_eq!(s.language, "system");
        assert_eq!(s.close_action, "ask");
        assert_eq!(s.close_action(), CloseAction::Ask);
        assert!(!s.allow_experimental);
    }

    #[test]
    fn roundtrip_json() {
        let s = Settings { appearance: "dark".into(), language: "en-US".into(), autostart: true, close_action: "tray".into(), ..Default::default() };
        let j = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&j).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        let s: Settings = serde_json::from_str("{\"allow_experimental\":true}").unwrap();
        assert!(s.allow_experimental);
        assert_eq!(s.close_action, "ask");
    }

    #[test]
    fn old_close_to_tray_field_is_ignored() {
        // 旧版设置文件里只有 close_to_tray，读出来应是默认的 ask
        let s: Settings = serde_json::from_str("{\"appearance\":\"dark\",\"close_to_tray\":false}").unwrap();
        assert_eq!(s.appearance, "dark");
        assert_eq!(s.close_action, "ask");
    }

    #[test]
    fn effective_language_resolves() {
        let s = Settings { language: "zh-CN".into(), ..Default::default() };
        assert_eq!(s.effective_language(), "zh-CN");
        let s = Settings { language: "en-US".into(), ..Default::default() };
        assert_eq!(s.effective_language(), "en-US");
        let s = Settings { language: "system".into(), ..Default::default() };
        assert!(s.effective_language() == "zh-CN" || s.effective_language() == "en-US");
    }

    #[test]
    fn close_action_parses() {
        assert_eq!(CloseAction::parse("ask"), CloseAction::Ask);
        assert_eq!(CloseAction::parse("tray"), CloseAction::Tray);
        assert_eq!(CloseAction::parse("quit"), CloseAction::Quit);
        assert_eq!(CloseAction::parse("garbage"), CloseAction::Ask);
        assert_eq!(CloseAction::Tray.as_str(), "tray");
    }

    #[test]
    fn decide_matrix() {
        // 有托盘
        assert_eq!(decide(CloseAction::Ask, true, false), CloseDecision::ShowPrompt);
        assert_eq!(decide(CloseAction::Tray, true, false), CloseDecision::HideToTray);
        assert_eq!(decide(CloseAction::Quit, true, false), CloseDecision::Close);
        // 没有托盘：一律直接关闭（不让用户卡在无法退出的状态）
        assert_eq!(decide(CloseAction::Ask, false, false), CloseDecision::Close);
        assert_eq!(decide(CloseAction::Tray, false, false), CloseDecision::Close);
        assert_eq!(decide(CloseAction::Quit, false, false), CloseDecision::Close);
        // 正在退出
        assert_eq!(decide(CloseAction::Ask, true, true), CloseDecision::Close);
        assert_eq!(decide(CloseAction::Tray, true, true), CloseDecision::Close);
    }
}
