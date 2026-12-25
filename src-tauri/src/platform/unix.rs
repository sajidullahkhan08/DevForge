//! Best-effort macOS / Linux platform implementation.
//!
//! Environment changes are persisted in a managed JSON store
//! (`<data_dir>/unix_env.json`) and merged over the process environment for
//! reads. Activating them in login shells is documented as requiring a shell
//! restart / manual sourcing. Windows is the primary fully-integrated target.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::platform::Platform;
use crate::types::{default_data_dir, EnvScope};

#[derive(Debug, Default, Serialize, Deserialize)]
struct UnixEnvStore {
    user: HashMap<String, String>,
    system: HashMap<String, String>,
}

pub struct UnixPlatform {
    path: PathBuf,
    store: Mutex<UnixEnvStore>,
}

impl UnixPlatform {
    pub fn new() -> Self {
        let path = default_data_dir().join("unix_env.json");
        let store = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<UnixEnvStore>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            store: Mutex::new(store),
        }
    }

    fn save(&self) -> Result<()> {
        let store = self
            .store
            .lock()
            .map_err(|_| AppError::Other("unix env store lock poisoned".into()))?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&*store)?;
        std::fs::write(&self.path, json)?;
        Ok(())
    }
}

impl Default for UnixPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for UnixPlatform {
    fn name(&self) -> &'static str {
        if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        }
    }

    fn get_env_var(&self, scope: EnvScope, name: &str) -> Result<Option<String>> {
        let key = name.to_ascii_uppercase();
        let store = self
            .store
            .lock()
            .map_err(|_| AppError::Other("unix env store lock poisoned".into()))?;
        let managed = match scope {
            EnvScope::User => store.user.get(&key),
            EnvScope::System => store.system.get(&key),
        };
        if let Some(value) = managed {
            return Ok(Some(value.clone()));
        }
        if scope == EnvScope::User {
            return Ok(std::env::var(name).ok());
        }
        Ok(None)
    }

    fn set_env_var(&self, scope: EnvScope, name: &str, value: &str) -> Result<()> {
        if name.trim().is_empty() || name.contains('\0') || value.contains('\0') {
            return Err(AppError::Validation(
                "environment variable name/value must not be empty or contain NUL".into(),
            ));
        }
        if name.contains(|c: char| c.is_whitespace() || c == '=') {
            return Err(AppError::Validation(format!(
                "invalid environment variable name '{name}'"
            )));
        }
        let key = name.to_ascii_uppercase();
        {
            let mut store = self
                .store
                .lock()
                .map_err(|_| AppError::Other("unix env store lock poisoned".into()))?;
            match scope {
                EnvScope::User => {
                    store.user.insert(key, value.to_string());
                }
                EnvScope::System => {
                    store.system.insert(key, value.to_string());
                }
            }
        }
        self.save()
    }

    fn remove_env_var(&self, scope: EnvScope, name: &str) -> Result<()> {
        let key = name.to_ascii_uppercase();
        {
            let mut store = self
                .store
                .lock()
                .map_err(|_| AppError::Other("unix env store lock poisoned".into()))?;
            match scope {
                EnvScope::User => {
                    store.user.remove(&key);
                }
                EnvScope::System => {
                    store.system.remove(&key);
                }
            }
        }
        self.save()
    }

    fn registry_key_exists(&self, _key: &str) -> Result<bool> {
        Ok(false)
    }

    fn registry_read_string(&self, _key: &str, _value_name: &str) -> Result<Option<String>> {
        Ok(None)
    }

    fn service_exists(&self, name: &str) -> Result<bool> {
        if cfg!(target_os = "macos") {
            Ok(false)
        } else {
            // Check common systemd unit locations without shelling out.
            let candidates = [
                format!("/etc/systemd/system/{name}.service"),
                format!("/lib/systemd/system/{name}.service"),
                format!("/usr/lib/systemd/system/{name}.service"),
            ];
            Ok(candidates.iter().any(|p| std::path::Path::new(p).exists()))
        }
    }

    fn is_admin(&self) -> bool {
        // Effective UID 0 on Unix.
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim() == "0")
            .unwrap_or(false)
    }

    fn os_version(&self) -> String {
        let name = std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|raw| {
                raw.lines()
                    .find(|l| l.starts_with("PRETTY_NAME="))
                    .map(|l| {
                        l.trim_start_matches("PRETTY_NAME=")
                            .trim_matches('"')
                            .to_string()
                    })
            })
            .unwrap_or_else(|| {
                if cfg!(target_os = "macos") {
                    "macOS".to_string()
                } else {
                    "Linux".to_string()
                }
            });
        let kernel = std::process::Command::new("uname")
            .arg("-r")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        if kernel.is_empty() {
            name
        } else {
            format!("{name} (kernel {kernel})")
        }
    }
}
