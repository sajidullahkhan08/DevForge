//! Verification service: runs command, file, registry, service and WinGet
//! checks to confirm an installation works, persists every run and updates the
//! installation's verification status.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::error::{AppError, Result};
use crate::platform::{merged_path_string, run_command, Platform};
use crate::services::registry::RegistryService;
use crate::storage::database::outcome_to_str;
use crate::storage::Database;
use crate::types::{
    CheckType, InstallationMethod, OsFamily, PackageDefinition, VerificationCheck,
    VerificationCommand, VerificationOutcome, VerificationRun,
};
use crate::utils::path::{expand_template, resolve_path};

/// How much output to keep as evidence for a check.
const EVIDENCE_LIMIT: usize = 600;

pub struct VerificationService {
    registry: Arc<RegistryService>,
    db: Arc<Database>,
    platform: Arc<dyn Platform>,
    winget_checks: bool,
}

impl VerificationService {
    pub fn new(
        registry: Arc<RegistryService>,
        db: Arc<Database>,
        platform: Arc<dyn Platform>,
    ) -> Self {
        Self {
            registry,
            db,
            platform,
            winget_checks: true,
        }
    }

    /// Enable/disable the (slow) `winget list` check for WinGet packages.
    pub fn with_winget_checks(mut self, enabled: bool) -> Self {
        self.winget_checks = enabled;
        self
    }

    pub fn platform(&self) -> &Arc<dyn Platform> {
        &self.platform
    }

    /// Verify a package by id (uses the active installation directory when
    /// known).
    pub fn verify(&self, package_id: &str) -> Result<VerificationRun> {
        let pkg = self
            .registry
            .get(package_id)
            .ok_or_else(|| AppError::NotFound(format!("package '{package_id}' not found")))?;
        let install_dir = self
            .db
            .get_active_installation(package_id)?
            .and_then(|inst| inst.install_dir)
            .map(PathBuf::from);
        self.verify_package(&pkg, install_dir.as_deref())
    }

    /// Run all checks for a package, persist the run and update installation
    /// status.
    pub fn verify_package(
        &self,
        pkg: &PackageDefinition,
        install_dir: Option<&Path>,
    ) -> Result<VerificationRun> {
        let run = self.run_checks(pkg, install_dir);
        self.db.add_verification_run(&run)?;
        if let Some(mut inst) = self.db.get_active_installation(pkg.id.as_str())? {
            inst.verification_status = outcome_to_str(run.outcome).to_string();
            inst.updated_at = chrono::Utc::now();
            self.db.update_installation(&inst)?;
        }
        Ok(run)
    }

    /// Execute checks without persisting (used by the install engine, which
    /// records the run as part of its own bookkeeping).
    pub fn run_checks(
        &self,
        pkg: &PackageDefinition,
        install_dir: Option<&Path>,
    ) -> VerificationRun {
        let spec = &pkg.verification;
        let extra_dirs = self.install_path_entries(pkg, install_dir);
        let path_var = merged_path_string(&*self.platform, &extra_dirs);

        let (cmd_checks, file_checks, reg_checks, svc_checks) = std::thread::scope(|scope| {
            let cmd_handle = scope.spawn(|| {
                spec.commands
                    .iter()
                    .map(|cmd| self.run_command_check(cmd, &path_var))
                    .collect::<Vec<_>>()
            });
            let file_handle = scope.spawn(|| {
                spec.files
                    .iter()
                    .map(|file| self.run_file_check(file, install_dir))
                    .collect::<Vec<_>>()
            });
            let reg_handle = scope.spawn(|| {
                spec.registry_keys
                    .iter()
                    .map(|key| self.run_registry_check(key))
                    .collect::<Vec<_>>()
            });
            let svc_handle = scope.spawn(|| {
                spec.services
                    .iter()
                    .map(|name| self.run_service_check(name))
                    .collect::<Vec<_>>()
            });
            (
                cmd_handle.join().unwrap_or_default(),
                file_handle.join().unwrap_or_default(),
                reg_handle.join().unwrap_or_default(),
                svc_handle.join().unwrap_or_default(),
            )
        });

        let mut checks = Vec::new();
        checks.extend(cmd_checks);
        checks.extend(file_checks);
        checks.extend(reg_checks);
        checks.extend(svc_checks);
        if self.winget_checks && pkg.installation_method == InstallationMethod::WinGet {
            if let Some(winget_id) = pkg.winget_id.as_deref().filter(|s| !s.trim().is_empty()) {
                checks.push(self.run_winget_check(winget_id, &path_var));
            }
        }

        let outcome = match checks.len() {
            0 => VerificationOutcome::Unknown,
            total => {
                let passed = checks.iter().filter(|c| c.passed).count();
                if passed == total {
                    VerificationOutcome::Verified
                } else if passed > 0 {
                    VerificationOutcome::Partial
                } else {
                    VerificationOutcome::Failed
                }
            }
        };

        VerificationRun {
            id: uuid::Uuid::new_v4().to_string(),
            package_id: pkg.id.clone(),
            run_at: chrono::Utc::now(),
            outcome,
            checks,
        }
    }

    fn install_path_entries(
        &self,
        pkg: &PackageDefinition,
        install_dir: Option<&Path>,
    ) -> Vec<PathBuf> {
        let Some(dir) = install_dir else {
            return Vec::new();
        };
        let os = OsFamily::current();
        pkg.environment
            .as_ref()
            .map(|env| {
                env.path_entries_for(os)
                    .iter()
                    .map(|template| PathBuf::from(expand_template(template, dir)))
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn run_command_check(&self, cmd: &VerificationCommand, path_var: &str) -> VerificationCheck {
        let started = Instant::now();
        let name = if cmd.args.is_empty() {
            cmd.command.clone()
        } else {
            format!("{} {}", cmd.command, cmd.args.join(" "))
        };
        let timeout = Duration::from_millis(cmd.timeout_ms.max(500));
        match run_command(&cmd.command, &cmd.args, timeout, path_var) {
            Ok(out) => {
                let passed = match &cmd.expected_output {
                    Some(expected) if !expected.is_empty() => out.combined.contains(expected),
                    _ => out.success,
                };
                let error = if passed {
                    None
                } else if let Some(expected) = cmd.expected_output.as_deref() {
                    Some(format!(
                        "expected output '{expected}' not found (exit code {:?})",
                        out.exit_code
                    ))
                } else {
                    Some(format!("command exited with code {:?}", out.exit_code))
                };
                VerificationCheck {
                    check_type: CheckType::Command,
                    name,
                    passed,
                    evidence: Some(truncate(&out.combined, EVIDENCE_LIMIT)),
                    error,
                    duration_ms: started.elapsed().as_millis() as u64,
                }
            }
            Err(err) => VerificationCheck {
                check_type: CheckType::Command,
                name,
                passed: false,
                evidence: None,
                error: Some(err.to_string()),
                duration_ms: started.elapsed().as_millis() as u64,
            },
        }
    }

    fn run_file_check(&self, template: &str, install_dir: Option<&Path>) -> VerificationCheck {
        let started = Instant::now();
        let base = install_dir.unwrap_or_else(|| Path::new(""));
        let resolved = resolve_path(template, base);
        let path = resolved.to_string_lossy().to_string();
        let exists = resolved.exists();
        VerificationCheck {
            check_type: CheckType::File,
            name: format!("file: {path}"),
            passed: exists,
            evidence: exists.then(|| format!("exists: {path}")),
            error: (!exists).then(|| format!("file not found: {path}")),
            duration_ms: started.elapsed().as_millis() as u64,
        }
    }

    fn run_registry_check(&self, key: &str) -> VerificationCheck {
        let started = Instant::now();
        let result = self.platform.registry_key_exists(key);
        let (passed, evidence, error) = match result {
            Ok(true) => (true, Some(format!("registry key exists: {key}")), None),
            Ok(false) => (false, None, Some(format!("registry key not found: {key}"))),
            Err(err) => (false, None, Some(err.to_string())),
        };
        VerificationCheck {
            check_type: CheckType::Registry,
            name: format!("registry: {key}"),
            passed,
            evidence,
            error,
            duration_ms: started.elapsed().as_millis() as u64,
        }
    }

    fn run_service_check(&self, service: &str) -> VerificationCheck {
        let started = Instant::now();
        let result = self.platform.service_exists(service);
        let (passed, evidence, error) = match result {
            Ok(true) => (true, Some(format!("service exists: {service}")), None),
            Ok(false) => (false, None, Some(format!("service not found: {service}"))),
            Err(err) => (false, None, Some(err.to_string())),
        };
        VerificationCheck {
            check_type: CheckType::Service,
            name: format!("service: {service}"),
            passed,
            evidence,
            error,
            duration_ms: started.elapsed().as_millis() as u64,
        }
    }

    fn run_winget_check(&self, winget_id: &str, path_var: &str) -> VerificationCheck {
        let started = Instant::now();
        let args = vec![
            "list".to_string(),
            "--exact".to_string(),
            "--id".to_string(),
            winget_id.to_string(),
            "--accept-source-agreements".to_string(),
        ];
        let name = format!("winget list --exact --id {winget_id}");
        match run_command("winget", &args, Duration::from_secs(45), path_var) {
            Ok(out) => {
                let passed = out.success
                    && out
                        .combined
                        .to_ascii_lowercase()
                        .contains(&winget_id.to_ascii_lowercase());
                VerificationCheck {
                    check_type: CheckType::WinGet,
                    name,
                    passed,
                    evidence: Some(truncate(&out.combined, EVIDENCE_LIMIT)),
                    error: (!passed).then(|| "package was not listed by WinGet".to_string()),
                    duration_ms: started.elapsed().as_millis() as u64,
                }
            }
            Err(err) => VerificationCheck {
                check_type: CheckType::WinGet,
                name,
                passed: false,
                evidence: None,
                error: Some(err.to_string()),
                duration_ms: started.elapsed().as_millis() as u64,
            },
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::InMemoryPlatform;
    use crate::types::{
        Architecture, CheckType, Installation, PackageCategory, PackageId, RegistryVersion,
        VerificationSpec,
    };

    fn pkg_with(
        id: &str,
        method: InstallationMethod,
        verification: VerificationSpec,
        winget_id: Option<&str>,
    ) -> PackageDefinition {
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
            detection: Default::default(),
            environment: None,
            verification,
            installation_method: method,
            tags: vec![],
            platforms: vec![OsFamily::Windows, OsFamily::Macos, OsFamily::Linux],
            architectures: vec![Architecture::X64],
            requires_admin: false,
            requires_restart: false,
            winget_id: winget_id.map(|s| s.to_string()),
            installer_args: vec![],
            aliases: vec![],
            bundled: false,
        }
    }

    fn service(platform: Arc<InMemoryPlatform>) -> (VerificationService, Arc<Database>) {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc =
            VerificationService::new(registry, db.clone(), platform).with_winget_checks(false);
        (svc, db)
    }

    #[test]
    fn file_checks_pass_and_fail() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("tool.exe");
        std::fs::write(&existing, b"").unwrap();
        let platform = Arc::new(InMemoryPlatform::new());
        let (svc, _db) = service(platform);
        let pkg = pkg_with(
            "filecheck",
            InstallationMethod::Archive,
            VerificationSpec {
                files: vec![
                    "{install_dir}\\tool.exe".into(),
                    "{install_dir}\\missing.exe".into(),
                ],
                ..Default::default()
            },
            None,
        );
        let run = svc.verify_package(&pkg, Some(dir.path())).unwrap();
        assert_eq!(run.outcome, VerificationOutcome::Partial);
        assert_eq!(run.checks.len(), 2);
        assert!(run.checks[0].passed);
        assert!(!run.checks[1].passed);
        assert!(run.checks[1]
            .error
            .as_deref()
            .unwrap()
            .contains("not found"));
    }

    #[test]
    fn registry_and_service_checks() {
        let platform = Arc::new(InMemoryPlatform::new());
        platform.add_registry_key(r"HKCU\Software\Demo", "DisplayVersion", "1.0.0");
        platform.add_service("demosvc");
        let (svc, _db) = service(platform);
        let pkg = pkg_with(
            "regsvc",
            InstallationMethod::Archive,
            VerificationSpec {
                registry_keys: vec![
                    r"HKCU\Software\Demo".into(),
                    r"HKCU\Software\Missing".into(),
                ],
                services: vec!["demosvc".into(), "missingsvc".into()],
                ..Default::default()
            },
            None,
        );
        let run = svc.verify_package(&pkg, None).unwrap();
        assert_eq!(run.outcome, VerificationOutcome::Partial);
        assert_eq!(run.checks.iter().filter(|c| c.passed).count(), 2);
        assert!(run
            .checks
            .iter()
            .any(|c| c.check_type == CheckType::Registry));
        assert!(run
            .checks
            .iter()
            .any(|c| c.check_type == CheckType::Service));
    }

    #[cfg(windows)]
    #[test]
    fn command_checks_success_and_expected_output() {
        let platform = Arc::new(InMemoryPlatform::new());
        let (svc, _db) = service(platform);
        let pkg = pkg_with(
            "cmdcheck",
            InstallationMethod::Archive,
            VerificationSpec {
                commands: vec![
                    VerificationCommand {
                        command: "cmd".into(),
                        args: vec!["/C".into(), "echo devforge-ok".into()],
                        expected_output: Some("devforge-ok".into()),
                        timeout_ms: 10000,
                    },
                    VerificationCommand {
                        command: "cmd".into(),
                        args: vec!["/C".into(), "echo something-else".into()],
                        expected_output: Some("not-present".into()),
                        timeout_ms: 10000,
                    },
                ],
                ..Default::default()
            },
            None,
        );
        let run = svc.verify_package(&pkg, None).unwrap();
        assert_eq!(run.outcome, VerificationOutcome::Partial);
        assert!(run.checks[0].passed, "{:?}", run.checks[0]);
        assert!(!run.checks[1].passed);
        assert!(run.checks[0]
            .evidence
            .as_deref()
            .unwrap()
            .contains("devforge-ok"));
    }

    #[test]
    fn empty_spec_is_unknown() {
        let platform = Arc::new(InMemoryPlatform::new());
        let (svc, db) = service(platform);
        let pkg = pkg_with(
            "empty",
            InstallationMethod::Archive,
            Default::default(),
            None,
        );
        let run = svc.verify_package(&pkg, None).unwrap();
        assert_eq!(run.outcome, VerificationOutcome::Unknown);
        assert!(run.checks.is_empty());
        assert_eq!(db.list_verification_runs("empty").unwrap().len(), 1);
    }

    #[test]
    fn verify_persists_run_and_updates_installation_status() {
        let platform = Arc::new(InMemoryPlatform::new());
        platform.add_service("oksvc");
        let (svc, db) = service(platform);
        let now = chrono::Utc::now();
        db.record_installation(&Installation {
            id: "inst-1".into(),
            package_id: PackageId::new("svc-pkg").unwrap(),
            version: "1.0.0".into(),
            method: "archive".into(),
            source: "catalogue".into(),
            install_dir: None,
            detected_version: None,
            available_version: None,
            verification_status: "pending".into(),
            env_status: "applied".into(),
            is_active: true,
            installed_at: now,
            updated_at: now,
        })
        .unwrap();
        let pkg = pkg_with(
            "svc-pkg",
            InstallationMethod::Archive,
            VerificationSpec {
                services: vec!["oksvc".into()],
                ..Default::default()
            },
            None,
        );
        let run = svc.verify_package(&pkg, None).unwrap();
        assert_eq!(run.outcome, VerificationOutcome::Verified);
        assert_eq!(db.list_verification_runs("svc-pkg").unwrap().len(), 1);
        let inst = db.get_active_installation("svc-pkg").unwrap().unwrap();
        assert_eq!(inst.verification_status, "verified");
        // Verification by id via registry.
        let embedded = svc.verify("ripgrep").unwrap();
        assert_eq!(embedded.package_id.as_str(), "ripgrep");
        assert!(matches!(
            svc.verify("does-not-exist"),
            Err(AppError::NotFound(_))
        ));
    }

    #[cfg(windows)]
    #[test]
    fn winget_check_is_added_when_enabled() {
        let platform = Arc::new(InMemoryPlatform::new());
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let svc = VerificationService::new(registry, db, platform).with_winget_checks(true);
        let pkg = pkg_with(
            "wingetdemo",
            InstallationMethod::WinGet,
            VerificationSpec {
                files: vec![],
                ..Default::default()
            },
            Some("Definitely.Not.A.Real.Package.DevForge"),
        );
        let run = svc.run_checks(&pkg, None);
        assert!(run.checks.iter().any(|c| c.check_type == CheckType::WinGet));
        // The fake package id must not validate as installed.
        assert_ne!(run.outcome, VerificationOutcome::Verified);
    }
}
