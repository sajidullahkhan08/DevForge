//! DevForge Rust Edition backend library.

pub mod error;
pub mod platform;
pub mod services;
pub mod storage;
pub mod types;
pub mod utils;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub os: String,
    pub arch: String,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "DevForge".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running DevForge");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_reports_identity() {
        let info = app_info();
        assert_eq!(info.name, "DevForge");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert!(!info.os.is_empty());
    }
}
