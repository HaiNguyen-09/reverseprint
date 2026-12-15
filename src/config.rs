use std::env;
use std::fs;
use std::path::PathBuf;
use windows::core::{w, HSTRING, PWSTR};
use windows::Win32::Graphics::Printing::GetDefaultPrinterW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

use crate::printers;

const RUN_SUBKEY: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: windows::core::PCWSTR = w!("ReversePrint");

fn config_file_path() -> Option<PathBuf> {
    let appdata = env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("ReversePrint").join("config.ini"))
}

fn read_config_value(key: &str) -> Option<String> {
    let path = config_file_path()?;
    let contents = fs::read_to_string(path).ok()?;
    let prefix = format!("{key}=");
    for line in contents.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix(&prefix) {
            let val = val.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn write_config_value(key: &str, value: &str) -> Result<(), String> {
    let path = config_file_path().ok_or_else(|| "APPDATA not set".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let prefix = format!("{key}=");
    let mut lines: Vec<String> = existing
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with(&prefix))
        .collect();
    lines.push(format!("{key}={value}"));
    let content = lines.join("\r\n") + "\r\n";
    fs::write(&path, content).map_err(|e| format!("Failed to write config: {e}"))
}

pub fn get_target_printer() -> Option<String> {
    read_config_value("target_printer")
}

pub fn set_target_printer(name: &str) -> Result<(), String> {
    write_config_value("target_printer", name)
}

pub fn ensure_default_start_on_boot() {
    if read_config_value("boot_initialized").is_some() {
        return;
    }
    let _ = set_start_on_boot(true);
    let _ = write_config_value("boot_initialized", "1");
}

pub fn is_notifications_enabled() -> bool {
    match read_config_value("notifications").as_deref() {
        Some("0") => false,
        _ => true,
    }
}

pub fn set_notifications_enabled(enable: bool) -> Result<(), String> {
    write_config_value("notifications", if enable { "1" } else { "0" })
}

fn get_windows_default_printer() -> Option<String> {
    let mut size: u32 = 0;
    unsafe {
        let _ = GetDefaultPrinterW(PWSTR::null(), &mut size);
    }
    if size == 0 {
        return None;
    }
    let mut buf = vec![0u16; size as usize];
    let ok = unsafe { GetDefaultPrinterW(PWSTR(buf.as_mut_ptr()), &mut size) };
    if ok.as_bool() {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let name = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

pub fn ensure_default_printer() {
    let available = printers::list_target_printers();
    if let Some(current) = get_target_printer() {
        if available.iter().any(|p| p.eq_ignore_ascii_case(&current)) {
            return;
        }
    }
    if let Some(def) = get_windows_default_printer() {
        if !printers::is_virtual_printer_name(&def)
            && available.iter().any(|p| p.eq_ignore_ascii_case(&def))
        {
            let _ = set_target_printer(&def);
            return;
        }
    }
    if let Some(first) = available.first() {
        let _ = set_target_printer(first);
    }
}

pub fn is_start_on_boot() -> bool {
    let mut hkey = HKEY::default();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_READ, &mut hkey) };
    if status.is_err() {
        return false;
    }
    let mut data_type = Default::default();
    let mut size: u32 = 0;
    let query = unsafe {
        RegQueryValueExW(
            hkey,
            RUN_VALUE_NAME,
            None,
            Some(&mut data_type),
            None,
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    query.is_ok() && size > 0
}

pub fn set_start_on_boot(enable: bool) -> Result<(), String> {
    let mut hkey = HKEY::default();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_WRITE, &mut hkey) };
    if status.is_err() {
        return Err(format!("RegOpenKeyExW failed: {:?}", status));
    }

    let res = if enable {
        let exe_path = env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let quoted = format!("\"{}\"", exe_path.display());
        let wide = HSTRING::from(quoted);
        let bytes = unsafe {
            std::slice::from_raw_parts(wide.as_ptr() as *const u8, (wide.len() + 1) * 2)
        };
        unsafe { RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(bytes)) }
    } else {
        unsafe { RegDeleteValueW(hkey, RUN_VALUE_NAME) }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if res.is_ok() || !enable {
        Ok(())
    } else {
        Err(format!("Registry update failed: {:?}", res))
    }
}
