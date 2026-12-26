//! Application settings / configuration types.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::environment::PathStrategy;
use super::package::{EnvScope, InstallationMethod};

/// Theme selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// Application configuration persisted as JSON (`config.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub theme: Theme,
    pub startup_page: String,
    pub install_dir: PathBuf,
    pub install_scope: EnvScope,
    pub default_method: InstallationMethod,
    pub download_dir: PathBuf,
    pub concurrent_downloads: u8,
    pub auto_verify: bool,
    pub confirm_install: bool,
    pub env_scope: EnvScope,
    pub path_strategy: PathStrategy,
    pub backup_before_change: bool,
    pub notify_on_complete: bool,
    pub notify_on_failure: bool,
    pub notify_on_updates: bool,
    pub check_upstream_updates: bool,
    pub proxy_url: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        let data = default_data_dir();
        Self {
            theme: Theme::System,
            startup_page: "dashboard".to_string(),
            install_dir: data.join("tools"),
            install_scope: EnvScope::User,
            default_method: InstallationMethod::Auto,
            download_dir: data.join("downloads"),
            concurrent_downloads: 3,
            auto_verify: true,
            confirm_install: true,
            env_scope: EnvScope::User,
            path_strategy: PathStrategy::Append,
            backup_before_change: true,
            notify_on_complete: true,
            notify_on_failure: true,
            notify_on_updates: true,
            check_upstream_updates: true,
            proxy_url: String::new(),
        }
    }
}

impl AppConfig {
    /// Clamp and sanitize values after loading or patching.
    pub fn sanitize(&mut self) {
        self.concurrent_downloads = self.concurrent_downloads.clamp(1, 3);
        if self.startup_page.trim().is_empty() {
            self.startup_page = "dashboard".to_string();
        }
        if self.install_dir.as_os_str().is_empty() {
            self.install_dir = default_data_dir().join("tools");
        }
        if self.download_dir.as_os_str().is_empty() {
            self.download_dir = default_data_dir().join("downloads");
        }
        if !self.proxy_url.is_empty() {
            let trimmed = self.proxy_url.trim();
            self.proxy_url = if trimmed.contains("://") {
                trimmed.to_string()
            } else {
                format!("http://{trimmed}")
            };
        }
    }
}

/// Default per-user data directory for DevForge (overridable via DEVFORGE_DATA_DIR).
pub fn default_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("DEVFORGE_DATA_DIR") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    // Keep a distinct directory from the legacy Electron DevForge, which uses
    // `%APPDATA%\devforge` (case-insensitive same path on Windows) and owns a
    // different `devforge.db` schema / `config.json`.
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("DevForgeRust")
}

/// Partial update for settings; only present fields are applied.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfigPatch {
    #[serde(default)]
    pub theme: Option<Theme>,
    #[serde(default)]
    pub startup_page: Option<String>,
    #[serde(default)]
    pub install_dir: Option<PathBuf>,
    #[serde(default)]
    pub install_scope: Option<EnvScope>,
    #[serde(default)]
    pub default_method: Option<InstallationMethod>,
    #[serde(default)]
    pub download_dir: Option<PathBuf>,
    #[serde(default)]
    pub concurrent_downloads: Option<u8>,
    #[serde(default)]
    pub auto_verify: Option<bool>,
    #[serde(default)]
    pub confirm_install: Option<bool>,
    #[serde(default)]
    pub env_scope: Option<EnvScope>,
    #[serde(default)]
    pub path_strategy: Option<PathStrategy>,
    #[serde(default)]
    pub backup_before_change: Option<bool>,
    #[serde(default)]
    pub notify_on_complete: Option<bool>,
    #[serde(default)]
    pub notify_on_failure: Option<bool>,
    #[serde(default)]
    pub notify_on_updates: Option<bool>,
    #[serde(default)]
    pub check_upstream_updates: Option<bool>,
    #[serde(default)]
    pub proxy_url: Option<String>,
}

impl AppConfig {
    /// Apply a partial patch in place.
    pub fn apply_patch(&mut self, patch: AppConfigPatch) {
        if let Some(v) = patch.theme {
            self.theme = v;
        }
        if let Some(v) = patch.startup_page {
            self.startup_page = v;
        }
        if let Some(v) = patch.install_dir {
            self.install_dir = v;
        }
        if let Some(v) = patch.install_scope {
            self.install_scope = v;
        }
        if let Some(v) = patch.default_method {
            self.default_method = v;
        }
        if let Some(v) = patch.download_dir {
            self.download_dir = v;
        }
        if let Some(v) = patch.concurrent_downloads {
            self.concurrent_downloads = v;
        }
        if let Some(v) = patch.auto_verify {
            self.auto_verify = v;
        }
        if let Some(v) = patch.confirm_install {
            self.confirm_install = v;
        }
        if let Some(v) = patch.env_scope {
            self.env_scope = v;
        }
        if let Some(v) = patch.path_strategy {
            self.path_strategy = v;
        }
        if let Some(v) = patch.backup_before_change {
            self.backup_before_change = v;
        }
        if let Some(v) = patch.notify_on_complete {
            self.notify_on_complete = v;
        }
        if let Some(v) = patch.notify_on_failure {
            self.notify_on_failure = v;
        }
        if let Some(v) = patch.notify_on_updates {
            self.notify_on_updates = v;
        }
        if let Some(v) = patch.check_upstream_updates {
            self.check_upstream_updates = v;
        }
        if let Some(v) = patch.proxy_url {
            self.proxy_url = v;
        }
        self.sanitize();
    }
}
