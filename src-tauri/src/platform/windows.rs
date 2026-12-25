//! Windows platform implementation using Win32 APIs (Registry, Services,
//! environment broadcast). No PowerShell.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, LPARAM, WIN32_ERROR, WPARAM,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_CONFIG, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    HKEY_USERS, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE,
    REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS,
};
use windows::Win32::UI::Shell::IsUserAnAdmin;
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
};

use crate::error::{AppError, Result};
use crate::platform::Platform;
use crate::types::EnvScope;

const USER_ENV_KEY: &str = "Environment";
const SYSTEM_ENV_KEY: &str = "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment";

pub struct WindowsPlatform;

impl WindowsPlatform {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsPlatform {
    fn default() -> Self {
        Self::new()
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn env_key(scope: EnvScope) -> (HKEY, &'static str) {
    match scope {
        EnvScope::User => (HKEY_CURRENT_USER, USER_ENV_KEY),
        EnvScope::System => (HKEY_LOCAL_MACHINE, SYSTEM_ENV_KEY),
    }
}

fn split_key_path(path: &str) -> Result<(HKEY, String)> {
    let trimmed = path.trim().trim_start_matches("Computer\\");
    let (root_name, rest) = match trimmed.split_once('\\') {
        Some((r, rest)) => (r, rest),
        None => (trimmed, ""),
    };
    let root = match root_name.to_ascii_uppercase().as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => HKEY_CURRENT_USER,
        "HKLM" | "HKEY_LOCAL_MACHINE" => HKEY_LOCAL_MACHINE,
        "HKCR" | "HKEY_CLASSES_ROOT" => HKEY_CLASSES_ROOT,
        "HKU" | "HKEY_USERS" => HKEY_USERS,
        "HKCC" | "HKEY_CURRENT_CONFIG" => HKEY_CURRENT_CONFIG,
        _ => {
            return Err(AppError::Validation(format!(
                "unsupported registry key root in '{path}'"
            )))
        }
    };
    Ok((root, rest.to_string()))
}

fn open_key(
    root: HKEY,
    subkey: &str,
    sam: REG_SAM_FLAGS,
) -> std::result::Result<HKEY, WIN32_ERROR> {
    let wide = to_wide(subkey);
    let mut hkey = HKEY::default();
    let err = unsafe { RegOpenKeyExW(root, PCWSTR(wide.as_ptr()), None, sam, &mut hkey) };
    if err == ERROR_SUCCESS {
        Ok(hkey)
    } else {
        Err(err)
    }
}

fn map_reg_error(err: WIN32_ERROR, context: &str) -> AppError {
    let code = err.0;
    if code == 5 {
        AppError::PermissionDenied(format!(
            "{context}: access denied (administrator privileges required?)"
        ))
    } else if code == 2 {
        AppError::NotFound(format!("{context}: Windows error 2 (not found)"))
    } else {
        AppError::Platform(format!("{context}: Windows error {code}"))
    }
}

fn decode_reg_string(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Expand `%VAR%` references using the current process environment.
fn expand_percent(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            if name.is_empty() {
                out.push('%');
            } else if let Ok(v) = std::env::var(name) {
                out.push_str(&v);
            } else {
                out.push('%');
                out.push_str(name);
                out.push('%');
            }
            rest = &after[end + 1..];
        } else {
            out.push('%');
            out.push_str(after);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

fn read_value(hkey: HKEY, value_name: &str) -> Result<Option<(REG_VALUE_TYPE, Vec<u8>)>> {
    let wide = to_wide(value_name);
    let mut value_type = REG_VALUE_TYPE(0);
    let mut size: u32 = 0;
    let err = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wide.as_ptr()),
            None,
            Some(&mut value_type),
            None,
            Some(&mut size),
        )
    };
    if err == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if err != ERROR_SUCCESS {
        return Err(map_reg_error(
            err,
            &format!("read registry value '{value_name}'"),
        ));
    }
    let mut buf = vec![0u8; size as usize];
    let err = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wide.as_ptr()),
            None,
            Some(&mut value_type),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if err == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if err != ERROR_SUCCESS {
        return Err(map_reg_error(
            err,
            &format!("read registry value '{value_name}'"),
        ));
    }
    buf.truncate(size as usize);
    Ok(Some((value_type, buf)))
}

fn broadcast_environment_change() {
    let wide = to_wide("Environment");
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(wide.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            5000,
            None,
        );
    }
}

impl Platform for WindowsPlatform {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn path_var(&self) -> &'static str {
        "Path"
    }

    fn get_env_var(&self, scope: EnvScope, name: &str) -> Result<Option<String>> {
        let (root, subkey) = env_key(scope);
        let hkey = match open_key(root, subkey, KEY_READ) {
            Ok(k) => k,
            Err(err) if err == ERROR_FILE_NOT_FOUND => return Ok(None),
            Err(err) => return Err(map_reg_error(err, "open environment key")),
        };
        let result = (|| {
            let Some((value_type, bytes)) = read_value(hkey, name)? else {
                return Ok(None);
            };
            if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
                return Err(AppError::Platform(format!(
                    "environment value '{name}' has unexpected registry type {}",
                    value_type.0
                )));
            }
            let raw = decode_reg_string(&bytes);
            let value = if value_type == REG_EXPAND_SZ {
                expand_percent(&raw)
            } else {
                raw
            };
            Ok(Some(value))
        })();
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        result
    }

    fn set_env_var(&self, scope: EnvScope, name: &str, value: &str) -> Result<()> {
        if name.trim().is_empty() || name.contains('\0') || value.contains('\0') {
            return Err(AppError::Validation(
                "environment variable name/value must not be empty or contain NUL".into(),
            ));
        }
        let (root, subkey) = env_key(scope);
        let hkey: HKEY = match open_key(root, subkey, KEY_SET_VALUE) {
            Ok(k) => Ok(k),
            Err(err) if err == ERROR_FILE_NOT_FOUND && scope == EnvScope::User => {
                // The user Environment key always exists in practice, but create
                // it defensively.
                let wide = to_wide(subkey);
                let mut created = HKEY::default();
                let err = unsafe {
                    RegCreateKeyExW(
                        root,
                        PCWSTR(wide.as_ptr()),
                        None,
                        PCWSTR::null(),
                        REG_OPTION_NON_VOLATILE,
                        KEY_WRITE,
                        None,
                        &mut created,
                        None,
                    )
                };
                if err != ERROR_SUCCESS {
                    return Err(map_reg_error(err, "create environment key"));
                }
                Ok(created)
            }
            Err(err) => Err(map_reg_error(
                err,
                "open environment key for writing (system scope requires administrator)",
            )),
        }?;
        let result = (|| {
            let value_wide: Vec<u16> = OsStr::new(value)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let value_name = to_wide(name);
            let bytes = unsafe {
                std::slice::from_raw_parts(value_wide.as_ptr() as *const u8, value_wide.len() * 2)
            };
            let err = unsafe {
                RegSetValueExW(hkey, PCWSTR(value_name.as_ptr()), None, REG_SZ, Some(bytes))
            };
            if err != ERROR_SUCCESS {
                return Err(map_reg_error(
                    err,
                    &format!("set environment variable '{name}'"),
                ));
            }
            Ok(())
        })();
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        result?;
        broadcast_environment_change();
        Ok(())
    }

    fn remove_env_var(&self, scope: EnvScope, name: &str) -> Result<()> {
        let (root, subkey) = env_key(scope);
        let hkey = match open_key(root, subkey, KEY_SET_VALUE) {
            Ok(k) => k,
            Err(err) if err == ERROR_FILE_NOT_FOUND => return Ok(()),
            Err(err) => {
                return Err(map_reg_error(
                    err,
                    "open environment key for writing (system scope requires administrator)",
                ))
            }
        };
        let wide = to_wide(name);
        let err = unsafe { RegDeleteValueW(hkey, PCWSTR(wide.as_ptr())) };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if err == ERROR_SUCCESS || err == ERROR_FILE_NOT_FOUND {
            broadcast_environment_change();
            Ok(())
        } else {
            Err(map_reg_error(
                err,
                &format!("remove environment variable '{name}'"),
            ))
        }
    }

    fn registry_key_exists(&self, key: &str) -> Result<bool> {
        let (root, subkey) = split_key_path(key)?;
        match open_key(root, &subkey, KEY_READ) {
            Ok(hkey) => {
                unsafe {
                    let _ = RegCloseKey(hkey);
                }
                Ok(true)
            }
            Err(err) if err == ERROR_FILE_NOT_FOUND => Ok(false),
            Err(err) => Err(map_reg_error(err, &format!("open registry key '{key}'"))),
        }
    }

    fn registry_read_string(&self, key: &str, value_name: &str) -> Result<Option<String>> {
        let (root, subkey) = split_key_path(key)?;
        let hkey = match open_key(root, &subkey, KEY_READ) {
            Ok(k) => k,
            Err(err) if err == ERROR_FILE_NOT_FOUND => return Ok(None),
            Err(err) => return Err(map_reg_error(err, &format!("open registry key '{key}'"))),
        };
        let result = (|| {
            let Some((value_type, bytes)) = read_value(hkey, value_name)? else {
                return Ok(None);
            };
            if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
                return Ok(None);
            }
            Ok(Some(decode_reg_string(&bytes)))
        })();
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        result
    }

    fn service_exists(&self, name: &str) -> Result<bool> {
        let scm = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }
            .map_err(|e| AppError::Platform(format!("open service manager: {e}")))?;
        let wide = to_wide(name);
        let svc = unsafe { OpenServiceW(scm, PCWSTR(wide.as_ptr()), SERVICE_QUERY_STATUS) };
        let exists = svc.is_ok();
        if let Ok(handle) = svc {
            unsafe {
                let _ = CloseServiceHandle(handle);
            }
        }
        unsafe {
            let _ = CloseServiceHandle(scm);
        }
        Ok(exists)
    }

    fn is_admin(&self) -> bool {
        unsafe { IsUserAnAdmin().as_bool() }
    }

    fn os_version(&self) -> String {
        let key = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let product = self.registry_read_string(key, "ProductName").ok().flatten();
        let display = self
            .registry_read_string(key, "DisplayVersion")
            .ok()
            .flatten();
        let build = self
            .registry_read_string(key, "CurrentBuild")
            .ok()
            .flatten();
        match (product, display.or(build)) {
            (Some(p), Some(v)) => format!("{p} {v}"),
            (Some(p), None) => p,
            _ => format!("Windows {}", std::env::consts::OS),
        }
    }
}

/// Parse the value returned by `User` scope PATH reads without writing; used by
/// tests and diagnostics.
#[allow(dead_code)]
pub fn reg_value_type_is_string(value_type: REG_VALUE_TYPE) -> bool {
    value_type == REG_SZ || value_type == REG_EXPAND_SZ
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_path_parsing() {
        let (root, sub) = split_key_path(r"HKCU\Software\Python\PythonCore\3.14").unwrap();
        assert_eq!(root, HKEY_CURRENT_USER);
        assert_eq!(sub, r"Software\Python\PythonCore\3.14");
        let (root, sub) =
            split_key_path(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion").unwrap();
        assert_eq!(root, HKEY_LOCAL_MACHINE);
        assert!(sub.starts_with("SOFTWARE"));
        assert!(split_key_path(r"XX\Foo").is_err());
    }

    #[test]
    fn percent_expansion() {
        std::env::set_var("DEVFORGE_TEST_EXPAND", "xyz");
        assert_eq!(expand_percent("a%DEVFORGE_TEST_EXPAND%b"), "axyzb");
        assert_eq!(expand_percent("%%"), "%");
        assert_eq!(expand_percent("no vars"), "no vars");
        std::env::remove_var("DEVFORGE_TEST_EXPAND");
    }

    #[test]
    fn reads_existing_environment_and_system_info() {
        let p = WindowsPlatform::new();
        assert_eq!(p.name(), "windows");
        // The user PATH key always exists.
        let path = p.get_env_var(EnvScope::User, "PATH").unwrap();
        assert!(path.is_some());
        assert!(p.registry_key_exists(r"HKCU\Environment").unwrap());
        assert!(!p
            .registry_key_exists(r"HKCU\Software\DevForgeNonexistentKey\X")
            .unwrap());
        assert!(!p
            .service_exists("devforge-definitely-not-a-service")
            .unwrap());
        assert!(!p.os_version().is_empty());
    }

    #[test]
    fn registry_read_string_reads_known_value() {
        let p = WindowsPlatform::new();
        let key = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        if p.registry_key_exists(key).unwrap_or(false) {
            let product = p.registry_read_string(key, "ProductName").unwrap();
            assert!(product.is_some());
        }
        assert_eq!(
            p.registry_read_string(r"HKCU\Software\DevForgeNonexistentKey", "X")
                .unwrap(),
            None
        );
    }
}
