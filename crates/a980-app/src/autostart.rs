//! 开机自启：HKCU\Software\Microsoft\Windows\CurrentVersion\Run 值 `A980Driver`

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "A980Driver";

/// 当前 exe 路径（带引号）加上 `--tray` 参数
pub fn command_line() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\" --tray", exe.display()))
}

/// 读出注册表里当前登记的命令行（没有返回 None）
pub fn registered_command() -> Option<String> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = winreg::RegKey::open_subkey(&hkcu, RUN_KEY).ok()?;
    key.get_value::<String, _>(VALUE_NAME).ok()
}

/// 是否已开启自启（以注册表值存在为准，不比对路径）
pub fn is_enabled() -> bool {
    registered_command().is_some()
}

/// 开启自启：写入当前 exe 路径 + --tray
pub fn enable() -> Result<(), String> {
    let cmd = command_line().ok_or("取不到当前程序路径")?;
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let (key, _) = winreg::RegKey::create_subkey(&hkcu, RUN_KEY).map_err(|e| e.to_string())?;
    key.set_value(VALUE_NAME, &cmd).map_err(|e| e.to_string())
}

/// 关闭自启：删除注册表值（不存在也算成功）
pub fn disable() -> Result<(), String> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = match winreg::RegKey::open_subkey_with_flags(&hkcu, RUN_KEY, winreg::enums::KEY_SET_VALUE) {
        Ok(k) => k,
        Err(_) => return Ok(()),
    };
    match key.delete_value(VALUE_NAME) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn set(enabled: bool) -> Result<(), String> {
    if enabled { enable() } else { disable() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_quotes_exe_and_adds_tray() {
        let c = command_line().expect("exe path");
        assert!(c.starts_with('"'));
        assert!(c.ends_with("\" --tray"));
    }
}
