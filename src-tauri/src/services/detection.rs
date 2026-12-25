//! Detection service: identifies installed software via database records,
//! registry keys, command probes, file presence and services, with a TTL cache.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::error::{AppError, Result};
use crate::platform::{merged_path_string, run_command_line, Platform};
use crate::services::registry::RegistryService;
use crate::storage::Database;
use crate::types::{Confidence, DetectionResult, DetectionSource, PackageDefinition, PackageId};
use crate::utils::path::expand_template;
use crate::utils::version::extract_version;

const DEFAULT_TTL: Duration = Duration::from_secs(30);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone)]
struct CacheEntry {
    result: DetectionResult,
    at: Instant,
}

/// Detects installed tools and their versions.
pub struct DetectionService {
    registry: Arc<RegistryService>,
    db: Arc<Database>,
    platform: Arc<dyn Platform>,
    cache: RwLock<HashMap<String, CacheEntry>>,
    ttl: Duration,
}

impl DetectionService {
    pub fn new(
        registry: Arc<RegistryService>,
        db: Arc<Database>,
        platform: Arc<dyn Platform>,
    ) -> Self {
        Self {
            registry,
            db,
            platform,
            cache: RwLock::new(HashMap::new()),
            ttl: DEFAULT_TTL,
        }
    }

    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    pub fn platform(&self) -> &Arc<dyn Platform> {
        &self.platform
    }

    /// Detect a package by id.
    pub fn detect_id(&self, package_id: &str) -> Result<DetectionResult> {
        let pkg = self
            .registry
            .get(package_id)
            .ok_or_else(|| AppError::NotFound(format!("package '{package_id}' not found")))?;
        self.detect(&pkg)
    }

    /// Detect whether a package is installed and which version.
    pub fn detect(&self, pkg: &PackageDefinition) -> Result<DetectionResult> {
        if let Ok(cache) = self.cache.read() {
            if let Some(entry) = cache.get(pkg.id.as_str()) {
                if entry.at.elapsed() < self.ttl {
                    return Ok(entry.result.clone());
                }
            }
        }
        let result = self.detect_uncached(pkg)?;
        if let Ok(mut cache) = self.cache.write() {
            cache.insert(
                pkg.id.to_string(),
                CacheEntry {
                    result: result.clone(),
                    at: Instant::now(),
                },
            );
        }
        Ok(result)
    }

    /// Detect every package in the registry.
    pub fn detect_batch(&self, packages: &[PackageDefinition]) -> Vec<DetectionResult> {
        packages
            .iter()
            .map(|pkg| {
                self.detect(pkg)
                    .unwrap_or_else(|_| DetectionResult::not_installed(pkg.id.clone()))
            })
            .collect()
    }

    /// Detect all registered packages, preserving registry order.
    pub fn detect_all(&self) -> Vec<(String, DetectionResult)> {
        let packages = self.registry.packages();
        packages
            .into_iter()
            .map(|pkg| {
                let result = self
                    .detect(&pkg)
                    .unwrap_or_else(|_| DetectionResult::not_installed(pkg.id.clone()));
                (pkg.id.to_string(), result)
            })
            .collect()
    }

    /// Drop a package's cached detection result.
    pub fn invalidate(&self, package_id: &str) {
        if let Ok(mut cache) = self.cache.write() {
            cache.remove(package_id);
        }
    }

    /// Drop all cached detection results.
    pub fn invalidate_all(&self) {
        if let Ok(mut cache) = self.cache.write() {
            cache.clear();
        }
    }

    fn detect_uncached(&self, pkg: &PackageDefinition) -> Result<DetectionResult> {
        // 1. Database record of an installation we performed.
        if let Some(inst) = self.db.get_active_installation(pkg.id.as_str())? {
            return Ok(DetectionResult {
                package_id: pkg.id.clone(),
                installed: true,
                version: inst
                    .detected_version
                    .clone()
                    .or_else(|| Some(inst.version.clone())),
                install_dir: inst.install_dir.clone().map(PathBuf::from),
                source: DetectionSource::Database,
                evidence: vec![format!(
                    "database: installed {} ({}) at {}",
                    inst.version,
                    inst.method,
                    inst.installed_at.to_rfc2822()
                )],
                confidence: Confidence::High,
                detected_at: chrono::Utc::now(),
            });
        }

        // 2. Windows registry keys.
        if !pkg.detection.registry_keys.is_empty() {
            let mut evidence = Vec::new();
            let mut version = None;
            let mut install_dir = None;
            for key in &pkg.detection.registry_keys {
                match self.platform.registry_key_exists(key) {
                    Ok(true) => {
                        evidence.push(format!("registry: {key}"));
                        let display = self
                            .platform
                            .registry_read_string(key, "DisplayVersion")
                            .ok()
                            .flatten()
                            .or_else(|| {
                                self.platform
                                    .registry_read_string(key, "Version")
                                    .ok()
                                    .flatten()
                            })
                            .or_else(|| self.platform.registry_read_string(key, "").ok().flatten());
                        if let Some(v) = display {
                            version = extract_version(&v).or(Some(v));
                        } else if version.is_none() {
                            version = key.rsplit('\\').next().and_then(extract_version);
                        }
                        if install_dir.is_none() {
                            install_dir = self
                                .platform
                                .registry_read_string(key, "InstallLocation")
                                .ok()
                                .flatten()
                                .or_else(|| {
                                    self.platform
                                        .registry_read_string(key, "InstallPath")
                                        .ok()
                                        .flatten()
                                })
                                .filter(|s| !s.trim().is_empty())
                                .map(PathBuf::from);
                        }
                    }
                    Ok(false) => {}
                    Err(err) => {
                        tracing::debug!("registry detection for {} failed: {err}", pkg.id);
                    }
                }
            }
            if !evidence.is_empty() {
                return Ok(DetectionResult {
                    package_id: pkg.id.clone(),
                    installed: true,
                    version,
                    install_dir,
                    source: DetectionSource::Registry,
                    evidence,
                    confidence: Confidence::High,
                    detected_at: chrono::Utc::now(),
                });
            }
        }

        // 3. Command probes.
        if !pkg.detection.commands.is_empty() {
            let path_var = merged_path_string(&*self.platform, &[]);
            let mut evidence = Vec::new();
            let mut version = None;
            for line in &pkg.detection.commands {
                match run_command_line(line, COMMAND_TIMEOUT, &path_var) {
                    Ok(out) if out.success => {
                        let found = extract_version(&out.combined);
                        evidence.push(format!(
                            "command: {line} -> {}",
                            truncate(&out.combined, 200)
                        ));
                        if version.is_none() {
                            version = found;
                        }
                    }
                    Ok(out) => {
                        tracing::debug!(
                            "detection probe '{}' for {} exited with {:?}",
                            line,
                            pkg.id,
                            out.exit_code
                        );
                    }
                    Err(err) => {
                        tracing::debug!("detection probe '{}' for {} failed: {err}", line, pkg.id);
                    }
                }
            }
            if !evidence.is_empty() {
                let confidence = if version.is_some() {
                    Confidence::High
                } else {
                    Confidence::Medium
                };
                return Ok(DetectionResult {
                    package_id: pkg.id.clone(),
                    installed: true,
                    version,
                    install_dir: None,
                    source: DetectionSource::CommandOutput,
                    evidence,
                    confidence,
                    detected_at: chrono::Utc::now(),
                });
            }
        }

        // 4. File presence.
        if !pkg.detection.paths.is_empty() {
            let mut evidence = Vec::new();
            let mut install_dir = None;
            for template in &pkg.detection.paths {
                let expanded = expand_detection_path(template);
                let path = PathBuf::from(&expanded);
                if path.exists() {
                    evidence.push(format!("file: {expanded}"));
                    if install_dir.is_none() {
                        install_dir = path
                            .parent()
                            .map(|p| p.to_path_buf())
                            .filter(|p| !p.as_os_str().is_empty());
                    }
                }
            }
            if !evidence.is_empty() {
                return Ok(DetectionResult {
                    package_id: pkg.id.clone(),
                    installed: true,
                    version: None,
                    install_dir,
                    source: DetectionSource::FilePresence,
                    evidence,
                    confidence: Confidence::Medium,
                    detected_at: chrono::Utc::now(),
                });
            }
        }

        // 5. Services.
        if !pkg.detection.services.is_empty() {
            let mut evidence = Vec::new();
            for service in &pkg.detection.services {
                if self.platform.service_exists(service).unwrap_or(false) {
                    evidence.push(format!("service: {service}"));
                }
            }
            if !evidence.is_empty() {
                return Ok(DetectionResult {
                    package_id: pkg.id.clone(),
                    installed: true,
                    version: None,
                    install_dir: None,
                    source: DetectionSource::Service,
                    evidence,
                    confidence: Confidence::Medium,
                    detected_at: chrono::Utc::now(),
                });
            }
        }

        Ok(DetectionResult::not_installed(pkg.id.clone()))
    }
}

/// Expand `{home}` and `%VAR%` placeholders in detection paths.
pub fn expand_detection_path(template: &str) -> String {
    let install_dir = PathBuf::new();
    let mut expanded = expand_template(template, &install_dir);
    if cfg!(windows) {
        expanded = expand_percent_vars(&expanded);
    }
    expanded
}

fn expand_percent_vars(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            if let Ok(v) = std::env::var(name) {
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

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut short: String = text.chars().take(max).collect();
        short.push('…');
        short
    }
}

/// Convenience helper to build a `PackageId` for tests.
#[allow(dead_code)]
pub fn pid(raw: &str) -> PackageId {
    PackageId::new(raw).expect("valid package id")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::InMemoryPlatform;
    use crate::types::{
        Architecture, DetectionSpec, Installation, InstallationMethod, OsFamily, PackageCategory,
        RegistryVersion,
    };

    fn test_pkg(id: &str, detection: DetectionSpec) -> PackageDefinition {
        PackageDefinition {
            id: PackageId::new(id).unwrap(),
            name: id.to_string(),
            description: String::new(),
            category: PackageCategory::Utility,
            icon: None,
            homepage: None,
            license: None,
            versions: vec![RegistryVersion {
                version: "1.0.0".into(),
                is_default: true,
                release_date: None,
                download_url: None,
                checksum: None,
                size_bytes: None,
                assets: vec![],
            }],
            dependencies: vec![],
            detection,
            environment: None,
            verification: Default::default(),
            installation_method: InstallationMethod::Archive,
            tags: vec![],
            platforms: vec![OsFamily::Windows, OsFamily::Macos, OsFamily::Linux],
            architectures: vec![Architecture::X64, Architecture::Arm64],
            requires_admin: false,
            requires_restart: false,
            winget_id: None,
            installer_args: vec![],
            aliases: vec![],
            bundled: false,
        }
    }

    fn service(platform: Arc<dyn Platform>, db: Arc<Database>) -> DetectionService {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        DetectionService::new(registry, db, platform)
    }

    #[test]
    fn database_installation_is_detected_first() {
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let now = chrono::Utc::now();
        db.record_installation(&Installation {
            id: "i1".into(),
            package_id: PackageId::new("ripgrep").unwrap(),
            version: "16.0.0".into(),
            method: "archive".into(),
            source: "catalogue".into(),
            install_dir: Some("C:/tools/ripgrep/16.0.0".into()),
            detected_version: None,
            available_version: None,
            verification_status: "verified".into(),
            env_status: "applied".into(),
            is_active: true,
            installed_at: now,
            updated_at: now,
        })
        .unwrap();
        let svc = service(platform, db);
        let result = svc.detect_id("ripgrep").unwrap();
        assert!(result.installed);
        assert_eq!(result.version.as_deref(), Some("16.0.0"));
        assert_eq!(result.source, DetectionSource::Database);
        assert_eq!(result.confidence, Confidence::High);
        assert!(result.install_dir.is_some());
    }

    #[test]
    fn registry_key_detection() {
        let platform = Arc::new(InMemoryPlatform::new());
        platform.add_registry_key(
            r"HKCU\Software\Python\PythonCore\3.14",
            "DisplayVersion",
            "3.14.11",
        );
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = service(platform, db);
        let pkg = test_pkg(
            "demo",
            DetectionSpec {
                registry_keys: vec![r"HKCU\Software\Python\PythonCore\3.14".into()],
                ..Default::default()
            },
        );
        let result = svc.detect(&pkg).unwrap();
        assert!(result.installed);
        assert_eq!(result.version.as_deref(), Some("3.14.11"));
        assert_eq!(result.source, DetectionSource::Registry);
        assert_eq!(result.confidence, Confidence::High);
    }

    #[test]
    fn file_and_service_detection() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("mytool.exe");
        std::fs::write(&exe, b"").unwrap();
        let platform = Arc::new(InMemoryPlatform::new());
        platform.add_service("mytoolsvc");
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = service(platform, db);

        let pkg = test_pkg(
            "filetool",
            DetectionSpec {
                paths: vec![exe.to_string_lossy().into_owned()],
                ..Default::default()
            },
        );
        let result = svc.detect(&pkg).unwrap();
        assert!(result.installed);
        assert_eq!(result.source, DetectionSource::FilePresence);
        assert_eq!(result.confidence, Confidence::Medium);
        assert_eq!(result.install_dir.as_deref(), Some(dir.path()));

        let pkg = test_pkg(
            "svctool",
            DetectionSpec {
                services: vec!["mytoolsvc".into()],
                ..Default::default()
            },
        );
        let result = svc.detect(&pkg).unwrap();
        assert!(result.installed);
        assert_eq!(result.source, DetectionSource::Service);
    }

    #[test]
    fn not_installed_result() {
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = service(platform, db);
        let pkg = test_pkg(
            "missing",
            DetectionSpec {
                paths: vec!["C:/definitely/not/here/nothing.exe".into()],
                services: vec!["no-such-service".into()],
                ..Default::default()
            },
        );
        let result = svc.detect(&pkg).unwrap();
        assert!(!result.installed);
        assert_eq!(result.source, DetectionSource::NotInstalled);
        assert_eq!(result.confidence, Confidence::Certain);
        assert!(result.version.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn command_probe_detection() {
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = service(platform, db);
        let pkg = test_pkg(
            "cmdtool",
            DetectionSpec {
                commands: vec!["cmd /C echo cmdtool version 4.5.6".into()],
                ..Default::default()
            },
        );
        let result = svc.detect(&pkg).unwrap();
        assert!(result.installed);
        assert_eq!(result.source, DetectionSource::CommandOutput);
        assert_eq!(result.version.as_deref(), Some("4.5.6"));
    }

    #[test]
    fn cache_can_be_invalidated() {
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = service(platform.clone(), db);
        let pkg = test_pkg(
            "cached",
            DetectionSpec {
                registry_keys: vec![r"HKCU\Software\Demo".into()],
                ..Default::default()
            },
        );
        assert!(!svc.detect(&pkg).unwrap().installed);
        platform.add_registry_key(r"HKCU\Software\Demo", "DisplayVersion", "2.0.0");
        // Still cached as not installed.
        assert!(!svc.detect(&pkg).unwrap().installed);
        svc.invalidate("cached");
        let result = svc.detect(&pkg).unwrap();
        assert!(result.installed);
        assert_eq!(result.version.as_deref(), Some("2.0.0"));
        svc.invalidate_all();
    }

    #[test]
    fn detect_all_returns_every_registered_package() {
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = service(platform, db);
        let results = svc.detect_all();
        assert!(results.len() >= 15);
        for (id, result) in &results {
            assert_eq!(id, result.package_id.as_str());
        }
    }

    #[test]
    fn unknown_id_is_an_error() {
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = service(platform, db);
        assert!(matches!(
            svc.detect_id("nope-nope"),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn detection_path_expansion() {
        let expanded = expand_detection_path("{home}/tools");
        assert!(!expanded.contains("{home}"));
        #[cfg(windows)]
        {
            std::env::set_var("DEVFORGE_TEST_DIR", "C:\\DevForge");
            assert_eq!(
                expand_detection_path("%DEVFORGE_TEST_DIR%\\bin"),
                "C:\\DevForge\\bin"
            );
            std::env::remove_var("DEVFORGE_TEST_DIR");
        }
    }
}
