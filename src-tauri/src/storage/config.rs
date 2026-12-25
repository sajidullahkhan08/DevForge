//! JSON configuration service (`config.json`).

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use crate::error::{AppError, Result};
use crate::types::{AppConfig, AppConfigPatch};

/// Loads, validates, updates and persists application settings.
pub struct ConfigService {
    path: PathBuf,
    config: RwLock<AppConfig>,
}

impl ConfigService {
    /// Load configuration from `<data_dir>/config.json`.
    ///
    /// Missing files produce defaults (and are written out) with install and
    /// download directories rooted under `data_dir`. Corrupt files are backed
    /// up as `config.json.bak` and replaced with defaults; the app never
    /// crashes on bad config.
    pub fn load(data_dir: &Path) -> Result<Self> {
        let path = data_dir.join("config.json");
        let mut config = if path.exists() {
            match std::fs::read_to_string(&path)
                .map_err(AppError::from)
                .and_then(|raw| serde_json::from_str::<AppConfig>(&raw).map_err(AppError::from))
            {
                Ok(mut cfg) => {
                    cfg.sanitize();
                    cfg
                }
                Err(err) => {
                    tracing::warn!("invalid config.json ({err}); backing up and using defaults");
                    let backup = data_dir.join("config.json.bak");
                    let _ = std::fs::copy(&path, backup);
                    default_config_for(data_dir)
                }
            }
        } else {
            default_config_for(data_dir)
        };

        let service = Self {
            path: path.clone(),
            config: RwLock::new(config.clone()),
        };
        // Persist defaults/normalized config so the file exists.
        config = service.get();
        let _ = config;
        service.save()?;
        Ok(service)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn get(&self) -> AppConfig {
        self.config
            .read()
            .map(|c| c.clone())
            .unwrap_or_else(|_| AppConfig::default())
    }

    /// Apply a partial patch, persist, and return the new config.
    pub fn update(&self, patch: AppConfigPatch) -> Result<AppConfig> {
        {
            let mut cfg = self
                .config
                .write()
                .map_err(|_| AppError::Other("config lock poisoned".into()))?;
            cfg.apply_patch(patch);
        }
        self.save()?;
        Ok(self.get())
    }

    /// Replace the entire config (used by tests / import).
    pub fn replace(&self, mut config: AppConfig) -> Result<AppConfig> {
        config.sanitize();
        {
            let mut cfg = self
                .config
                .write()
                .map_err(|_| AppError::Other("config lock poisoned".into()))?;
            *cfg = config;
        }
        self.save()?;
        Ok(self.get())
    }

    pub fn save(&self) -> Result<()> {
        let cfg = self.get();
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&cfg)?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

/// Defaults whose managed directories live under `data_dir`.
fn default_config_for(data_dir: &Path) -> AppConfig {
    let mut cfg = AppConfig {
        install_dir: data_dir.join("tools"),
        download_dir: data_dir.join("downloads"),
        ..AppConfig::default()
    };
    cfg.sanitize();
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{EnvScope, Theme};

    #[test]
    fn defaults_are_created_and_saved() {
        let dir = tempfile::tempdir().unwrap();
        let svc = ConfigService::load(dir.path()).unwrap();
        let cfg = svc.get();
        assert!(dir.path().join("config.json").exists());
        assert_eq!(cfg.concurrent_downloads, 3);
        assert_eq!(cfg.env_scope, EnvScope::User);
        assert_eq!(cfg.install_dir, dir.path().join("tools"));
        assert_eq!(cfg.download_dir, dir.path().join("downloads"));
    }

    #[test]
    fn patch_updates_and_persists() {
        let dir = tempfile::tempdir().unwrap();
        let svc = ConfigService::load(dir.path()).unwrap();
        let updated = svc
            .update(AppConfigPatch {
                theme: Some(Theme::Dark),
                concurrent_downloads: Some(9),
                proxy_url: Some("localhost:8080".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(updated.theme, Theme::Dark);
        assert_eq!(updated.concurrent_downloads, 3, "clamped to 3");
        assert_eq!(updated.proxy_url, "http://localhost:8080");

        let reloaded = ConfigService::load(dir.path()).unwrap();
        assert_eq!(reloaded.get().theme, Theme::Dark);
    }

    #[test]
    fn corrupt_config_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.json"), "{ not json").unwrap();
        let svc = ConfigService::load(dir.path()).unwrap();
        assert_eq!(svc.get().concurrent_downloads, 3);
        assert!(dir.path().join("config.json.bak").exists());
        // The bad file is replaced with valid JSON.
        let raw = std::fs::read_to_string(dir.path().join("config.json")).unwrap();
        assert!(serde_json::from_str::<AppConfig>(&raw).is_ok());
    }
}
