//! Installation engine: executes one package installation end-to-end
//! (download → verify checksum → extract/install → configure environment →
//! verify → record), with cancellation, rollback of failed archive installs
//! and uninstall support.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use async_trait::async_trait;

use crate::error::{AppError, Result};
use crate::platform::{merged_path_string, run_command, Platform};
use crate::services::archive::extract_archive;
use crate::services::download::{sha256_file, DownloadService, ProgressCallback};
use crate::services::environment::EnvironmentService;
use crate::services::queue::QueueExecutor;
use crate::services::registry::RegistryService;
use crate::services::verification::VerificationService;
use crate::storage::database::outcome_to_str;
use crate::storage::Database;
use crate::types::{
    normalize_checksum, Activity, Architecture, DownloadProgress, DownloadRequest, EnvMutation,
    EnvPreview, EnvScope, InstallProgressEvent, InstallResult, InstallState, Installation,
    InstallationMethod, OsFamily, PackageDefinition, PathStrategy, QueueItemInfo,
    VerificationOutcome,
};
use crate::utils::path::expand_template;

/// Callback used to report installation progress events.
pub type InstallEventCallback = Arc<dyn Fn(InstallProgressEvent) + Send + Sync>;

/// Engine configuration derived from `AppConfig`.
#[derive(Debug, Clone)]
pub struct InstallEngineOptions {
    /// Root directory under which every package gets
    /// `<install_root>/<package_id>/<version>/`.
    pub install_root: PathBuf,
    /// Directory used to cache downloaded archives.
    pub download_dir: PathBuf,
    /// Scope used when adding PATH entries.
    pub env_scope: EnvScope,
    /// Whether new PATH entries are prepended or appended.
    pub path_strategy: PathStrategy,
    /// Run verification checks after installing.
    pub auto_verify: bool,
}

impl InstallEngineOptions {
    pub fn new(install_root: PathBuf, download_dir: PathBuf) -> Self {
        Self {
            install_root,
            download_dir,
            env_scope: EnvScope::User,
            path_strategy: PathStrategy::Append,
            auto_verify: true,
        }
    }

    pub fn with_env(mut self, scope: EnvScope, strategy: PathStrategy) -> Self {
        self.env_scope = scope;
        self.path_strategy = strategy;
        self
    }

    pub fn with_auto_verify(mut self, auto_verify: bool) -> Self {
        self.auto_verify = auto_verify;
        self
    }
}

/// Executes package installations and uninstalls.
pub struct InstallEngine {
    registry: Arc<RegistryService>,
    db: Arc<Database>,
    platform: Arc<dyn Platform>,
    env: Arc<EnvironmentService>,
    verification: Arc<VerificationService>,
    download: Arc<DownloadService>,
    /// Mutable so settings changes (install dir, env scope, auto-verify, ...)
    /// take effect without restarting the queue worker.
    options: RwLock<InstallEngineOptions>,
}

impl InstallEngine {
    pub fn new(
        registry: Arc<RegistryService>,
        db: Arc<Database>,
        platform: Arc<dyn Platform>,
        env: Arc<EnvironmentService>,
        verification: Arc<VerificationService>,
        download: Arc<DownloadService>,
        options: InstallEngineOptions,
    ) -> Self {
        Self {
            registry,
            db,
            platform,
            env,
            verification,
            download,
            options: RwLock::new(options),
        }
    }

    /// Current engine options (snapshot).
    pub fn options(&self) -> InstallEngineOptions {
        let guard = self.options.read().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    }

    /// Replace engine options (called when settings are updated).
    pub fn set_options(&self, options: InstallEngineOptions) {
        let mut guard = self.options.write().unwrap_or_else(|e| e.into_inner());
        *guard = options;
    }

    /// Versioned install directory for a package (`<root>/<id>/<version>`).
    pub fn install_dir_for(&self, pkg: &PackageDefinition, version: &str) -> PathBuf {
        let safe_version = version.replace(['/', '\\', ':'], "_");
        self.options()
            .install_root
            .join(pkg.id.as_str())
            .join(safe_version)
    }

    /// Deterministic cache path for a package archive.
    pub fn archive_cache_path(&self, pkg: &PackageDefinition, version: &str, url: &str) -> PathBuf {
        self.options()
            .download_dir
            .join(archive_cache_file_name(pkg.id.as_str(), version, url))
    }

    /// Resolve the effective installation method for a package.
    pub fn resolve_method(
        &self,
        pkg: &PackageDefinition,
        _version: &str,
    ) -> Result<InstallationMethod> {
        match pkg.installation_method {
            InstallationMethod::Auto => {
                if OsFamily::current() == OsFamily::Windows
                    && pkg
                        .winget_id
                        .as_deref()
                        .is_some_and(|id| !id.trim().is_empty())
                {
                    Ok(InstallationMethod::WinGet)
                } else if pkg
                    .default_version()
                    .and_then(|v| v.resolve_download(OsFamily::current(), Architecture::current()))
                    .is_some()
                {
                    Ok(InstallationMethod::Archive)
                } else {
                    Err(AppError::Platform(format!(
                        "no installation method is available for '{}' on this platform",
                        pkg.id
                    )))
                }
            }
            InstallationMethod::ProjectRecipe => Err(AppError::Platform(format!(
                "'{}' can only be installed as part of a project recipe",
                pkg.id
            ))),
            other => Ok(other),
        }
    }

    /// Execute a queue item (looks the package up in the registry and calls
    /// [`execute_package`](Self::execute_package)).
    pub async fn execute_step(
        &self,
        item: &QueueItemInfo,
        progress: InstallEventCallback,
        cancel: Arc<AtomicBool>,
    ) -> Result<InstallResult> {
        let pkg = self.registry.get(item.package_id.as_str()).ok_or_else(|| {
            AppError::NotFound(format!("package '{}' not found", item.package_id))
        })?;
        self.execute_package(item, &pkg, progress, cancel).await
    }

    /// Execute a queue item for an explicit package definition (download,
    /// install, configure, verify, record).
    pub async fn execute_package(
        &self,
        item: &QueueItemInfo,
        pkg: &PackageDefinition,
        progress: InstallEventCallback,
        cancel: Arc<AtomicBool>,
    ) -> Result<InstallResult> {
        let version_str = match &item.version {
            Some(v) => {
                if pkg.version(v).is_none() {
                    return Err(AppError::NotFound(format!(
                        "version '{v}' of '{}' is not available",
                        pkg.id
                    )));
                }
                pkg.version(v)
                    .map(|ver| ver.version.clone())
                    .unwrap_or_else(|| v.clone())
            }
            None => pkg
                .default_version()
                .map(|v| v.version.clone())
                .ok_or_else(|| AppError::NotFound(format!("'{}' has no versions", pkg.id)))?,
        };
        let method = self.resolve_method(pkg, &version_str)?;

        emit_progress(
            &progress,
            &item.id,
            pkg.id.as_str(),
            Some(&version_str),
            InstallState::Preparing,
            None,
            Some(format!("Preparing {} {}", pkg.name, version_str)),
            None,
            None,
        );
        let mut cleanup_dir: Option<PathBuf> = None;
        let mut env_cleanup: Vec<String> = Vec::new();
        let outcome = self
            .run_pipeline(
                &item.id,
                pkg,
                &version_str,
                method,
                &progress,
                &cancel,
                &mut cleanup_dir,
                &mut env_cleanup,
            )
            .await;
        match outcome {
            Ok(result) => Ok(result),
            Err(err) => {
                if let Some(dir) = &cleanup_dir {
                    if dir.exists() {
                        let _ = std::fs::remove_dir_all(dir);
                    }
                }
                // Undo environment changes made by this failed attempt so PATH
                // never points at a removed install directory.
                for backup_id in &env_cleanup {
                    if let Err(revert_err) = self.env.revert(backup_id) {
                        tracing::warn!(
                            "could not revert environment backup {backup_id} after failed install: {revert_err}"
                        );
                    }
                }
                if matches!(err, AppError::Cancelled) {
                    emit_progress(
                        &progress,
                        &item.id,
                        pkg.id.as_str(),
                        Some(&version_str),
                        InstallState::Cancelled,
                        None,
                        Some("Installation cancelled".into()),
                        None,
                        None,
                    );
                } else {
                    emit_progress(
                        &progress,
                        &item.id,
                        pkg.id.as_str(),
                        Some(&version_str),
                        InstallState::Failed,
                        None,
                        Some(err.to_string()),
                        None,
                        None,
                    );
                }
                Err(err)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_pipeline(
        &self,
        item_id: &str,
        pkg: &PackageDefinition,
        version_str: &str,
        method: InstallationMethod,
        progress: &InstallEventCallback,
        cancel: &Arc<AtomicBool>,
        cleanup_dir: &mut Option<PathBuf>,
        env_cleanup: &mut Vec<String>,
    ) -> Result<InstallResult> {
        check_cancel(cancel)?;
        let started = Instant::now();
        let os = OsFamily::current();
        let arch = Architecture::current();
        let mut install_dir: Option<PathBuf> = None;
        let mut notes: Vec<String> = Vec::new();
        let mut needs_restart = false;
        // Used to replace a previously active installation cleanly: its PATH
        // entries are swapped and its old version directory is removed after
        // the new installation has been recorded.
        let previous_install_dir: Option<PathBuf> = self
            .db
            .get_active_installation(pkg.id.as_str())?
            .and_then(|inst| inst.install_dir)
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty());

        match method {
            InstallationMethod::Archive => {
                let version = pkg
                    .version(version_str)
                    .or_else(|| pkg.default_version())
                    .ok_or_else(|| {
                        AppError::NotFound(format!("'{}' has no version '{version_str}'", pkg.id))
                    })?;
                let (url, checksum, size) =
                    version.resolve_download(os, arch).ok_or_else(|| {
                        AppError::Platform(format!(
                            "no download is available for '{}' on {}/{}",
                            pkg.id,
                            os.label(),
                            arch_label(arch)
                        ))
                    })?;
                let archive_path = self.archive_cache_path(pkg, &version.version, &url);
                if let Some(parent) = archive_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }

                // Reuse a cached archive when its size and checksum still match.
                let mut reuse = false;
                if archive_path.exists() {
                    let size_ok = match size {
                        Some(expected) => tokio::fs::metadata(&archive_path)
                            .await
                            .map(|m| m.len() == expected)
                            .unwrap_or(false),
                        None => true,
                    };
                    if size_ok {
                        match &checksum {
                            Some(expected) => {
                                if let Ok(actual) = sha256_file(&archive_path).await {
                                    reuse = actual == normalize_checksum(expected);
                                }
                            }
                            None => reuse = true,
                        }
                    }
                }

                if reuse {
                    let cached_size = tokio::fs::metadata(&archive_path)
                        .await
                        .map(|m| m.len())
                        .ok();
                    emit_progress(
                        progress,
                        item_id,
                        pkg.id.as_str(),
                        Some(version_str),
                        InstallState::Downloading { progress: 100.0 },
                        Some(100.0),
                        Some("Reusing cached download".into()),
                        cached_size,
                        size.or(cached_size),
                    );
                } else {
                    emit_progress(
                        progress,
                        item_id,
                        pkg.id.as_str(),
                        Some(version_str),
                        InstallState::Downloading { progress: 0.0 },
                        Some(0.0),
                        Some(format!("Downloading {}", pkg.name)),
                        Some(0),
                        size,
                    );
                    let cb = progress.clone();
                    let cb_item = item_id.to_string();
                    let cb_pkg = pkg.id.to_string();
                    let cb_version = version_str.to_string();
                    let dl_cb: ProgressCallback = Arc::new(move |p: DownloadProgress| {
                        emit_progress(
                            &cb,
                            &cb_item,
                            &cb_pkg,
                            Some(&cb_version),
                            InstallState::Downloading {
                                progress: p.percent,
                            },
                            Some(p.percent),
                            None,
                            Some(p.downloaded_bytes),
                            p.total_bytes,
                        );
                    });
                    let request = DownloadRequest {
                        url: url.clone(),
                        dest: archive_path.clone(),
                        expected_checksum: checksum.clone(),
                        expected_size: size,
                    };
                    self.download
                        .download_cancellable(request, Some(dl_cb), cancel.clone())
                        .await?;
                }
                check_cancel(cancel)?;

                let target_dir = self.install_dir_for(pkg, &version.version);
                emit_progress(
                    progress,
                    item_id,
                    pkg.id.as_str(),
                    Some(version_str),
                    InstallState::Installing,
                    None,
                    Some("Extracting archive".into()),
                    None,
                    None,
                );
                let archive_for_task = archive_path.clone();
                let target_for_task = target_dir.clone();
                let summary = tokio::task::spawn_blocking(move || {
                    extract_archive(&archive_for_task, &target_for_task, true)
                })
                .await
                .map_err(|e| AppError::Other(format!("archive extraction task failed: {e}")))??;
                *cleanup_dir = Some(target_dir.clone());
                notes.push(format!(
                    "extracted {} entries ({} bytes)",
                    summary.entries, summary.bytes
                ));
                if let Some(root) = &summary.stripped_root {
                    tracing::debug!("stripped archive root folder '{root}' for {}", pkg.id);
                }
                install_dir = Some(target_dir);
            }
            InstallationMethod::WinGet => {
                if os != OsFamily::Windows {
                    return Err(AppError::Platform(
                        "WinGet installation is only supported on Windows".into(),
                    ));
                }
                let winget_id = pkg
                    .winget_id
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        AppError::Platform(format!("package '{}' has no WinGet id", pkg.id))
                    })?;
                if pkg.requires_admin && !self.platform.is_admin() {
                    return Err(AppError::PermissionDenied(format!(
                        "installing '{}' requires administrator privileges",
                        pkg.name
                    )));
                }
                emit_progress(
                    progress,
                    item_id,
                    pkg.id.as_str(),
                    Some(version_str),
                    InstallState::Installing,
                    None,
                    Some(format!("Running winget install {winget_id}")),
                    None,
                    None,
                );
                let path_var = merged_path_string(&*self.platform, &[]);
                let mut args = vec![
                    "install".to_string(),
                    "--exact".to_string(),
                    "--id".to_string(),
                    winget_id.to_string(),
                    "--silent".to_string(),
                    "--accept-package-agreements".to_string(),
                    "--accept-source-agreements".to_string(),
                    "--disable-interactivity".to_string(),
                ];
                args.extend(pkg.installer_args.iter().cloned());
                let output = tokio::task::spawn_blocking(move || {
                    run_command("winget", &args, Duration::from_secs(1800), &path_var)
                })
                .await
                .map_err(|e| AppError::Other(format!("winget task failed: {e}")))??;
                let lower = output.combined.to_ascii_lowercase();
                let already_installed = lower.contains("already installed");
                if !output.success && !already_installed {
                    return Err(AppError::InstallationFailed(format!(
                        "winget install failed (exit code {:?}): {}",
                        output.exit_code,
                        truncate(&output.combined, 600)
                    )));
                }
                if already_installed {
                    notes.push("already installed via WinGet".into());
                }
                if lower.contains("reboot") || lower.contains("restart") {
                    needs_restart = true;
                }
                notes.push(truncate(&output.combined, 300));

                // Best-effort install directory lookup from declared registry keys.
                'outer: for key in &pkg.detection.registry_keys {
                    for value_name in ["InstallLocation", "InstallPath", "InstallDir"] {
                        if let Ok(Some(location)) =
                            self.platform.registry_read_string(key, value_name)
                        {
                            if !location.trim().is_empty() {
                                install_dir = Some(PathBuf::from(location));
                                break 'outer;
                            }
                        }
                    }
                }
            }
            InstallationMethod::OfficialInstaller => {
                if os != OsFamily::Windows {
                    return Err(AppError::Platform(
                        "official installers are only supported on Windows".into(),
                    ));
                }
                let version = pkg
                    .version(version_str)
                    .or_else(|| pkg.default_version())
                    .ok_or_else(|| {
                        AppError::NotFound(format!("'{}' has no version '{version_str}'", pkg.id))
                    })?;
                let (url, checksum, size) =
                    version.resolve_download(os, arch).ok_or_else(|| {
                        AppError::Platform(format!(
                            "no installer download is available for '{}' on {}/{}",
                            pkg.id,
                            os.label(),
                            arch_label(arch)
                        ))
                    })?;
                let installer_path = self.archive_cache_path(pkg, &version.version, &url);
                if let Some(parent) = installer_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                let is_msi = url
                    .split(['?', '#'])
                    .next()
                    .unwrap_or(&url)
                    .to_ascii_lowercase()
                    .ends_with(".msi");
                let mut reuse = false;
                if installer_path.exists() {
                    match &checksum {
                        Some(expected) => {
                            if let Ok(actual) = sha256_file(&installer_path).await {
                                reuse = actual == normalize_checksum(expected);
                            }
                        }
                        None => reuse = true,
                    }
                }
                if !reuse {
                    emit_progress(
                        progress,
                        item_id,
                        pkg.id.as_str(),
                        Some(version_str),
                        InstallState::Downloading { progress: 0.0 },
                        Some(0.0),
                        Some(format!("Downloading installer for {}", pkg.name)),
                        Some(0),
                        size,
                    );
                    let cb = progress.clone();
                    let cb_item = item_id.to_string();
                    let cb_pkg = pkg.id.to_string();
                    let cb_version = version_str.to_string();
                    let dl_cb: ProgressCallback = Arc::new(move |p: DownloadProgress| {
                        emit_progress(
                            &cb,
                            &cb_item,
                            &cb_pkg,
                            Some(&cb_version),
                            InstallState::Downloading {
                                progress: p.percent,
                            },
                            Some(p.percent),
                            None,
                            Some(p.downloaded_bytes),
                            p.total_bytes,
                        );
                    });
                    self.download
                        .download_cancellable(
                            DownloadRequest {
                                url: url.clone(),
                                dest: installer_path.clone(),
                                expected_checksum: checksum.clone(),
                                expected_size: size,
                            },
                            Some(dl_cb),
                            cancel.clone(),
                        )
                        .await?;
                }
                check_cancel(cancel)?;
                emit_progress(
                    progress,
                    item_id,
                    pkg.id.as_str(),
                    Some(version_str),
                    InstallState::Installing,
                    None,
                    Some(format!("Running installer for {}", pkg.name)),
                    None,
                    None,
                );
                let path_var = merged_path_string(&*self.platform, &[]);
                let (program, args) = if is_msi {
                    let mut args = vec![
                        "/i".to_string(),
                        installer_path.to_string_lossy().to_string(),
                        "/qn".to_string(),
                        "/norestart".to_string(),
                    ];
                    args.extend(pkg.installer_args.iter().cloned());
                    ("msiexec".to_string(), args)
                } else {
                    let mut args = pkg.installer_args.clone();
                    if args.is_empty() {
                        args.push("/S".to_string());
                    }
                    (installer_path.to_string_lossy().to_string(), args)
                };
                let output = tokio::task::spawn_blocking(move || {
                    run_command(&program, &args, Duration::from_secs(1800), &path_var)
                })
                .await
                .map_err(|e| AppError::Other(format!("installer task failed: {e}")))??;
                // 3010 = success, reboot required.
                let reboot_required = !output.success && output.combined.contains("3010");
                if !output.success && !reboot_required {
                    return Err(AppError::InstallationFailed(format!(
                        "installer failed (exit code {:?}): {}",
                        output.exit_code,
                        truncate(&output.combined, 600)
                    )));
                }
                if reboot_required {
                    needs_restart = true;
                }
                notes.push(truncate(&output.combined, 300));
            }
            other => {
                return Err(AppError::Platform(format!(
                    "installation method '{}' is not supported by the engine",
                    other.label()
                )));
            }
        }

        // ---- Configure environment -------------------------------------
        check_cancel(cancel)?;
        emit_progress(
            progress,
            item_id,
            pkg.id.as_str(),
            Some(version_str),
            InstallState::Configuring,
            None,
            Some("Configuring environment".into()),
            None,
            None,
        );
        let backups_before: HashSet<String> = self
            .env
            .list_backups()
            .map(|backups| backups.into_iter().map(|b| b.id).collect())
            .unwrap_or_default();
        let env_preview =
            self.apply_environment(pkg, install_dir.as_deref(), previous_install_dir.as_deref())?;
        if let Ok(backups) = self.env.list_backups() {
            for backup in backups {
                if !backups_before.contains(&backup.id) {
                    env_cleanup.push(backup.id);
                }
            }
        }
        let env_status = match &env_preview {
            None => "notRequired",
            Some(preview) if preview.changes.is_empty() => "alreadySatisfied",
            Some(_) => "applied",
        };

        // ---- Verify ----------------------------------------------------
        let auto_verify = self.options().auto_verify;
        let outcome = if auto_verify {
            emit_progress(
                progress,
                item_id,
                pkg.id.as_str(),
                Some(version_str),
                InstallState::Verifying,
                None,
                Some("Verifying installation".into()),
                None,
                None,
            );
            let verification = self.verification.clone();
            let pkg_for_check = pkg.clone();
            let dir_for_check = install_dir.clone();
            let run = tokio::task::spawn_blocking(move || {
                verification.run_checks(&pkg_for_check, dir_for_check.as_deref())
            })
            .await
            .map_err(|e| AppError::Other(format!("verification task failed: {e}")))?;
            self.db.add_verification_run(&run)?;
            if run.outcome == VerificationOutcome::Failed {
                let failed: Vec<String> = run
                    .checks
                    .iter()
                    .filter(|c| !c.passed)
                    .map(|c| {
                        c.error
                            .clone()
                            .unwrap_or_else(|| format!("{} failed", c.name))
                    })
                    .collect();
                return Err(AppError::VerificationFailed(format!(
                    "verification failed for '{}': {}",
                    pkg.id,
                    truncate(&failed.join("; "), 500)
                )));
            }
            if run.outcome == VerificationOutcome::Partial {
                notes.push("verification partially passed".into());
            }
            run.outcome
        } else {
            VerificationOutcome::Unknown
        };

        // ---- Record installation --------------------------------------
        let now = chrono::Utc::now();
        let install_dir_string = install_dir
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        let installation = Installation {
            id: uuid::Uuid::new_v4().to_string(),
            package_id: pkg.id.clone(),
            version: version_str.to_string(),
            method: method_str(method).to_string(),
            source: "catalogue".to_string(),
            install_dir: install_dir_string.clone(),
            detected_version: Some(version_str.to_string()),
            available_version: None,
            verification_status: outcome_to_str(outcome).to_string(),
            env_status: env_status.to_string(),
            is_active: true,
            installed_at: now,
            updated_at: now,
        };
        // Remove the previous version's directory only when the new install
        // landed in a different place inside the managed install root.
        let mut remove_paths: Vec<PathBuf> = Vec::new();
        if let Some(previous) = &previous_install_dir {
            if install_dir.is_some()
                && install_dir.as_deref() != Some(previous.as_path())
                && self.is_within_install_root(previous)
                && previous.exists()
            {
                remove_paths.push(previous.clone());
            }
        }
        self.db
            .record_installation_replacing(&installation, &remove_paths)?;

        let mut title = format!("Installed {} {}", pkg.name, version_str);
        if needs_restart {
            title.push_str(" (restart required)");
        }
        let _ = self.db.add_activity(&Activity {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "install".to_string(),
            level: "success".to_string(),
            title,
            message: Some(format!(
                "Installed via {} ({}){}",
                method.label(),
                outcome_to_str(outcome),
                if notes.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", notes.join("; "))
                }
            )),
            package_id: Some(pkg.id.to_string()),
            created_at: now,
        });

        // Success: the installed files and environment backup must be kept.
        *cleanup_dir = None;
        env_cleanup.clear();

        let result = InstallResult {
            package_id: pkg.id.clone(),
            version: version_str.to_string(),
            method,
            install_dir: install_dir_string.unwrap_or_default(),
            success: true,
            verification: Some(outcome),
            message: (!notes.is_empty()).then(|| truncate(&notes.join("; "), 500)),
            duration_ms: started.elapsed().as_millis() as u64,
        };
        emit_progress(
            progress,
            item_id,
            pkg.id.as_str(),
            Some(version_str),
            InstallState::Completed,
            Some(100.0),
            Some(format!("Installed {} {}", pkg.name, version_str)),
            None,
            None,
        );
        Ok(result)
    }

    fn apply_environment(
        &self,
        pkg: &PackageDefinition,
        install_dir: Option<&Path>,
        previous_dir: Option<&Path>,
    ) -> Result<Option<EnvPreview>> {
        let Some(spec) = &pkg.environment else {
            return Ok(None);
        };
        let options = self.options();
        let os = OsFamily::current();
        let base = install_dir.unwrap_or_else(|| Path::new(""));
        let mut mutations: Vec<EnvMutation> = Vec::new();
        // Swap out PATH entries that point at a previous version's directory.
        if let Some(previous) = previous_dir {
            if install_dir != Some(previous) {
                let old_entries: Vec<String> = spec
                    .path_entries_for(os)
                    .iter()
                    .map(|template| expand_template(template, previous))
                    .filter(|entry| !entry.trim().is_empty())
                    .collect();
                if !old_entries.is_empty() {
                    mutations.push(EnvMutation::RemovePath {
                        scope: options.env_scope,
                        entries: old_entries,
                    });
                }
            }
        }
        let path_entries: Vec<String> = spec
            .path_entries_for(os)
            .iter()
            .filter(|template| install_dir.is_some() || !template.contains("{install_dir}"))
            .map(|template| expand_template(template, base))
            .filter(|entry| !entry.trim().is_empty())
            .collect();
        if !path_entries.is_empty() {
            mutations.push(EnvMutation::AddPath {
                scope: options.env_scope,
                entries: path_entries,
                strategy: Some(options.path_strategy),
            });
        }
        for variable in &spec.variables {
            let value = expand_template(&variable.value, base);
            mutations.push(EnvMutation::SetVariable {
                scope: variable.scope,
                name: variable.name.clone(),
                value,
            });
        }
        if mutations.is_empty() {
            return Ok(None);
        }
        Ok(Some(self.env.apply(mutations)?))
    }

    /// Uninstall an active installation. Archive packages have their install
    /// directory and environment entries removed; WinGet packages are removed
    /// through `winget uninstall`.
    pub async fn uninstall(&self, package_id: &str) -> Result<()> {
        let pkg = self
            .registry
            .get(package_id)
            .ok_or_else(|| AppError::NotFound(format!("package '{package_id}' not found")))?;
        let installation = self
            .db
            .get_active_installation(package_id)?
            .ok_or_else(|| AppError::NotFound(format!("'{package_id}' is not installed")))?;
        let method = method_from_str(&installation.method);
        let install_dir = installation
            .install_dir
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty());

        match method {
            InstallationMethod::Archive => {
                if let Some(dir) = &install_dir {
                    if !self.is_within_install_root(dir) {
                        return Err(AppError::Validation(format!(
                            "refusing to remove '{}': it is outside the configured install directory",
                            dir.display()
                        )));
                    }
                    if dir.exists() {
                        std::fs::remove_dir_all(dir)?;
                    }
                    if let Some(parent) = dir.parent() {
                        let _ = std::fs::remove_dir(parent); // only succeeds when empty
                    }
                }
                if let Some(spec) = &pkg.environment {
                    let base = install_dir.as_deref().unwrap_or_else(|| Path::new(""));
                    let mut mutations = Vec::new();
                    let entries: Vec<String> = spec
                        .path_entries_for(OsFamily::current())
                        .iter()
                        .filter(|template| {
                            install_dir.is_some() || !template.contains("{install_dir}")
                        })
                        .map(|template| expand_template(template, base))
                        .filter(|entry| !entry.trim().is_empty())
                        .collect();
                    if !entries.is_empty() {
                        mutations.push(EnvMutation::RemovePath {
                            scope: self.options().env_scope,
                            entries,
                        });
                    }
                    for variable in &spec.variables {
                        mutations.push(EnvMutation::RemoveVariable {
                            scope: variable.scope,
                            name: variable.name.clone(),
                        });
                    }
                    if !mutations.is_empty() {
                        if let Err(err) = self.env.apply(mutations) {
                            tracing::warn!(
                                "could not clean environment entries for {package_id}: {err}"
                            );
                        }
                    }
                }
            }
            InstallationMethod::WinGet => {
                if OsFamily::current() != OsFamily::Windows {
                    return Err(AppError::Platform(
                        "WinGet uninstall is only supported on Windows".into(),
                    ));
                }
                let winget_id = pkg
                    .winget_id
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        AppError::Platform(format!("package '{}' has no WinGet id", pkg.id))
                    })?;
                let path_var = merged_path_string(&*self.platform, &[]);
                let args = vec![
                    "uninstall".to_string(),
                    "--exact".to_string(),
                    "--id".to_string(),
                    winget_id.to_string(),
                    "--silent".to_string(),
                    "--disable-interactivity".to_string(),
                ];
                let output = tokio::task::spawn_blocking(move || {
                    run_command("winget", &args, Duration::from_secs(900), &path_var)
                })
                .await
                .map_err(|e| AppError::Other(format!("winget task failed: {e}")))??;
                let lower = output.combined.to_ascii_lowercase();
                let missing = lower.contains("no installed package")
                    || lower.contains("not installed")
                    || lower.contains("no package found");
                if !output.success && !missing {
                    return Err(AppError::InstallationFailed(format!(
                        "winget uninstall failed (exit code {:?}): {}",
                        output.exit_code,
                        truncate(&output.combined, 600)
                    )));
                }
            }
            other => {
                return Err(AppError::Platform(format!(
                    "automatic uninstall is not supported for '{}' installations",
                    other.label()
                )));
            }
        }

        self.db.deactivate_package(package_id)?;
        let _ = self.db.add_activity(&Activity {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "uninstall".to_string(),
            level: "info".to_string(),
            title: format!("Uninstalled {} {}", pkg.name, installation.version),
            message: Some(format!("Removed via {}", method.label())),
            package_id: Some(pkg.id.to_string()),
            created_at: chrono::Utc::now(),
        });
        Ok(())
    }

    fn is_within_install_root(&self, dir: &Path) -> bool {
        let root = self.options().install_root;
        if dir.starts_with(&root) {
            return true;
        }
        // Fall back to canonical paths when one of them exists.
        match (std::fs::canonicalize(&root), std::fs::canonicalize(dir)) {
            (Ok(root), Ok(dir)) => dir.starts_with(root),
            _ => false,
        }
    }
}

#[async_trait]
impl QueueExecutor for InstallEngine {
    async fn execute(
        &self,
        item: &QueueItemInfo,
        progress: InstallEventCallback,
        cancel: Arc<AtomicBool>,
    ) -> Result<InstallResult> {
        self.execute_step(item, progress, cancel).await
    }
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::SeqCst) {
        Err(AppError::Cancelled)
    } else {
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_progress(
    cb: &InstallEventCallback,
    item_id: &str,
    package_id: &str,
    version: Option<&str>,
    state: InstallState,
    progress: Option<f32>,
    message: Option<String>,
    downloaded_bytes: Option<u64>,
    total_bytes: Option<u64>,
) {
    cb(InstallProgressEvent {
        item_id: item_id.to_string(),
        package_id: package_id.to_string(),
        version: version.map(|v| v.to_string()),
        state,
        progress,
        message,
        downloaded_bytes,
        total_bytes,
        timestamp: chrono::Utc::now(),
    });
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

fn arch_label(arch: Architecture) -> &'static str {
    match arch {
        Architecture::X64 => "x64",
        Architecture::X86 => "x86",
        Architecture::Arm64 => "arm64",
    }
}

fn archive_cache_file_name(pkg_id: &str, version: &str, url: &str) -> String {
    fn clean(raw: &str) -> String {
        let mut out: String = raw
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if out.len() > 80 {
            out.truncate(80);
        }
        out
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = clean(path.rsplit('/').next().unwrap_or(""));
    let version = clean(version);
    if last.is_empty() || !last.contains('.') {
        format!("{pkg_id}-{version}.archive")
    } else {
        format!("{pkg_id}-{version}-{last}")
    }
}

/// Stable string representation stored in `installations.method`.
pub fn method_str(method: InstallationMethod) -> &'static str {
    match method {
        InstallationMethod::WinGet => "winget",
        InstallationMethod::Archive => "archive",
        InstallationMethod::OfficialInstaller => "officialInstaller",
        InstallationMethod::ProjectRecipe => "projectRecipe",
        InstallationMethod::Auto => "auto",
    }
}

pub fn method_from_str(raw: &str) -> InstallationMethod {
    match raw {
        "winget" => InstallationMethod::WinGet,
        "archive" => InstallationMethod::Archive,
        "officialInstaller" => InstallationMethod::OfficialInstaller,
        "projectRecipe" => InstallationMethod::ProjectRecipe,
        _ => InstallationMethod::Auto,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::InMemoryPlatform;
    use crate::types::{
        EnvVariable, EnvironmentSpec, InstallationMethod, PackageCategory, PackageId,
        RegistryVersion, VerificationSpec, VersionAsset,
    };
    use std::io::Write;

    const ZIP_MAGIC: &[u8] = b"PK\x03\x04";

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in files {
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    fn sha256_of(path: &Path) -> String {
        use sha2::{Digest, Sha256};
        let bytes = std::fs::read(path).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        hex::encode(hasher.finalize())
    }

    fn archive_pkg(
        id: &str,
        url: &str,
        checksum: Option<String>,
        size: Option<u64>,
    ) -> PackageDefinition {
        PackageDefinition {
            id: PackageId::new(id).unwrap(),
            name: format!("Demo {id}"),
            description: "test package".into(),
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
                assets: vec![VersionAsset {
                    os: OsFamily::current(),
                    arch: Architecture::current(),
                    url: url.into(),
                    checksum,
                    size_bytes: size,
                }],
            }],
            dependencies: vec![],
            detection: Default::default(),
            environment: Some(EnvironmentSpec {
                path_entries: vec!["{install_dir}".into()],
                unix_path_entries: None,
                variables: vec![EnvVariable {
                    name: "DEMO_HOME".into(),
                    value: "{install_dir}".into(),
                    scope: EnvScope::User,
                }],
            }),
            verification: VerificationSpec {
                files: vec!["{install_dir}/tool.exe".into()],
                ..Default::default()
            },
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

    struct Harness {
        engine: InstallEngine,
        platform: Arc<InMemoryPlatform>,
        db: Arc<Database>,
        pkg: PackageDefinition,
        _dir: tempfile::TempDir,
    }

    /// Build an engine whose package archive is already in the download cache,
    /// so the full pipeline runs without any network access.
    fn harness(zip_files: &[(&str, &[u8])], verification_files: Vec<String>) -> Harness {
        let dir = tempfile::tempdir().unwrap();
        let url = "https://example.invalid/demo-v1.0.0.zip";
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let env = Arc::new(EnvironmentService::new(
            platform.clone(),
            dir.path().join("backups"),
        ));
        let verification = Arc::new(
            VerificationService::new(registry.clone(), db.clone(), platform.clone())
                .with_winget_checks(false),
        );
        let download = Arc::new(DownloadService::with_defaults().unwrap());
        let options =
            InstallEngineOptions::new(dir.path().join("tools"), dir.path().join("downloads"));
        let engine = InstallEngine::new(
            registry.clone(),
            db.clone(),
            platform.clone(),
            env,
            verification,
            download,
            options,
        );

        // Create the archive and place it in the cache location.
        let tmp_zip = dir.path().join("source.zip");
        make_zip(&tmp_zip, zip_files);
        let checksum = sha256_of(&tmp_zip);
        let size = std::fs::metadata(&tmp_zip).unwrap().len();
        let mut pkg = archive_pkg("demo", url, Some(format!("sha256:{checksum}")), Some(size));
        pkg.verification.files = verification_files;

        // Register the test package in the registry so the engine and the
        // uninstall path resolve it by id.
        let pkg_file = dir.path().join("demo-package.json");
        std::fs::write(
            &pkg_file,
            serde_json::json!({ "packages": [&pkg] }).to_string(),
        )
        .unwrap();
        registry.load_package_file(&pkg_file).unwrap();

        let cache_path = engine.archive_cache_path(&pkg, "1.0.0", url);
        std::fs::create_dir_all(cache_path.parent().unwrap()).unwrap();
        std::fs::copy(&tmp_zip, &cache_path).unwrap();

        Harness {
            engine,
            platform,
            db,
            pkg,
            _dir: dir,
        }
    }

    fn item(pkg: &PackageDefinition) -> QueueItemInfo {
        let now = chrono::Utc::now();
        QueueItemInfo {
            id: "item-1".into(),
            package_id: pkg.id.clone(),
            version: Some("1.0.0".into()),
            state: crate::types::QueueItemState::Running,
            position: 1,
            plan_id: Some("plan-1".into()),
            is_dependency: false,
            error: None,
            attempts: 1,
            created_at: now,
            updated_at: now,
        }
    }

    type Recorded = Arc<std::sync::Mutex<Vec<InstallProgressEvent>>>;

    fn event_sink() -> (InstallEventCallback, Recorded) {
        let events: Recorded = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = events.clone();
        let cb: InstallEventCallback = Arc::new(move |ev| {
            sink.lock().unwrap().push(ev);
        });
        (cb, events)
    }

    #[test]
    fn archive_cache_names_are_deterministic_and_safe() {
        assert_eq!(
            archive_cache_file_name(
                "ripgrep",
                "16.0.0",
                "https://github.com/x/y/releases/download/16.0.0/ripgrep-16.0.0.zip?token=abc"
            ),
            "ripgrep-16.0.0-ripgrep-16.0.0.zip"
        );
        assert_eq!(
            archive_cache_file_name("demo", "1.0", "https://example.com/assets/12345"),
            "demo-1.0.archive"
        );
        assert_eq!(
            archive_cache_file_name("demo", "1.0", "https://example.com/a/b c.zip?x=1"),
            "demo-1.0-b_c.zip"
        );
    }

    #[test]
    fn method_strings_round_trip() {
        for m in [
            InstallationMethod::WinGet,
            InstallationMethod::Archive,
            InstallationMethod::OfficialInstaller,
            InstallationMethod::ProjectRecipe,
            InstallationMethod::Auto,
        ] {
            assert_eq!(method_from_str(method_str(m)), m);
        }
    }

    #[test]
    fn auto_method_resolution_prefers_winget_then_archive() {
        let dir = tempfile::tempdir().unwrap();
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let env = Arc::new(EnvironmentService::new(
            platform.clone(),
            dir.path().join("b"),
        ));
        let verification = Arc::new(
            VerificationService::new(registry.clone(), db.clone(), platform.clone())
                .with_winget_checks(false),
        );
        let engine = InstallEngine::new(
            registry.clone(),
            db,
            platform,
            env,
            verification,
            Arc::new(DownloadService::with_defaults().unwrap()),
            InstallEngineOptions::new(dir.path().join("tools"), dir.path().join("downloads")),
        );
        let mut pkg = archive_pkg("auto-demo", "https://example.invalid/a.zip", None, None);
        pkg.installation_method = InstallationMethod::Auto;
        assert_eq!(
            engine.resolve_method(&pkg, "1.0.0").unwrap(),
            InstallationMethod::Archive
        );
        pkg.winget_id = Some("Demo.Package".into());
        let resolved = engine.resolve_method(&pkg, "1.0.0").unwrap();
        if cfg!(windows) {
            assert_eq!(resolved, InstallationMethod::WinGet);
        } else {
            assert_eq!(resolved, InstallationMethod::Archive);
        }
        pkg.installation_method = InstallationMethod::ProjectRecipe;
        assert!(engine.resolve_method(&pkg, "1.0.0").is_err());
    }

    #[test]
    fn zip_helper_writes_real_archives() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.zip");
        make_zip(&path, &[("x.txt", b"hello")]);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(ZIP_MAGIC));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn full_archive_pipeline_installs_configures_verifies_and_records() {
        // The archive contains a single root folder which should be stripped.
        let h = harness(
            &[
                ("demo-v1.0.0/tool.exe", b"binary"),
                ("demo-v1.0.0/README.txt", b"docs"),
            ],
            vec![
                "{install_dir}/tool.exe".into(),
                "{install_dir}/README.txt".into(),
            ],
        );
        let (cb, events) = event_sink();
        let cancel = Arc::new(AtomicBool::new(false));
        let result = h.engine.execute(&item(&h.pkg), cb, cancel).await.unwrap();

        assert!(result.success);
        assert_eq!(result.version, "1.0.0");
        assert_eq!(result.method, InstallationMethod::Archive);
        assert_eq!(result.verification, Some(VerificationOutcome::Verified));
        let install_dir = PathBuf::from(&result.install_dir);
        assert!(install_dir.ends_with(Path::new("demo").join("1.0.0")));
        assert_eq!(
            std::fs::read(install_dir.join("tool.exe")).unwrap(),
            b"binary"
        );
        assert_eq!(
            std::fs::read(install_dir.join("README.txt")).unwrap(),
            b"docs"
        );

        // Environment: PATH entry prepended/appended and variable set.
        let path_entries = h.platform.get_path(EnvScope::User).unwrap();
        assert_eq!(
            path_entries,
            vec![install_dir.to_string_lossy().to_string()]
        );
        assert_eq!(
            h.platform
                .get_env_var(EnvScope::User, "DEMO_HOME")
                .unwrap()
                .as_deref(),
            Some(install_dir.to_string_lossy().as_ref())
        );

        // Database record + verification run + activity.
        let inst = h.db.get_active_installation("demo").unwrap().unwrap();
        assert_eq!(inst.version, "1.0.0");
        assert_eq!(inst.method, "archive");
        assert_eq!(inst.verification_status, "verified");
        assert_eq!(inst.env_status, "applied");
        assert_eq!(
            inst.install_dir.as_deref(),
            Some(install_dir.to_string_lossy().as_ref())
        );
        let runs = h.db.list_verification_runs("demo").unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].outcome, VerificationOutcome::Verified);
        let activities =
            h.db.list_activities(&crate::types::ActivityFilter::default())
                .unwrap();
        assert!(activities
            .iter()
            .any(|a| a.kind == "install" && a.title.contains("Demo demo")));

        // Progress events went through all lifecycle stages.
        let events = events.lock().unwrap();
        let states: Vec<String> = events
            .iter()
            .map(|e| match &e.state {
                InstallState::Queued => "queued".into(),
                InstallState::Preparing => "preparing".into(),
                InstallState::Downloading { .. } => "downloading".into(),
                InstallState::Installing => "installing".into(),
                InstallState::Configuring => "configuring".into(),
                InstallState::Verifying => "verifying".into(),
                InstallState::Completed => "completed".into(),
                InstallState::Failed => "failed".into(),
                InstallState::Cancelled => "cancelled".into(),
            })
            .collect();
        for expected in [
            "preparing",
            "downloading",
            "installing",
            "configuring",
            "verifying",
            "completed",
        ] {
            assert!(
                states.iter().any(|s| s == expected),
                "missing {expected} in {states:?}"
            );
        }
        assert!(events.iter().all(|e| e.item_id == "item-1"));
        assert!(events.iter().all(|e| e.package_id == "demo"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn second_install_reuses_cached_archive_and_env() {
        let h = harness(
            &[("tool.exe", b"binary")],
            vec!["{install_dir}/tool.exe".into()],
        );
        let cancel = Arc::new(AtomicBool::new(false));
        h.engine
            .execute(&item(&h.pkg), event_sink().0, cancel.clone())
            .await
            .unwrap();
        let (cb, events) = event_sink();
        h.engine.execute(&item(&h.pkg), cb, cancel).await.unwrap();
        let events = events.lock().unwrap();
        assert!(events
            .iter()
            .any(|e| matches!(e.state, InstallState::Downloading { .. })
                && e.message.as_deref() == Some("Reusing cached download")));
        // Only one active installation; the old one was deactivated.
        assert_eq!(h.db.list_installations(true).unwrap().len(), 1);
        assert_eq!(h.db.list_installations(false).unwrap().len(), 2);
        // PATH must not contain duplicates.
        assert_eq!(h.platform.get_path(EnvScope::User).unwrap().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn verification_failure_rolls_back_install() {
        let h = harness(
            &[("tool.exe", b"binary")],
            vec!["{install_dir}/missing-file.exe".into()],
        );
        let (cb, events) = event_sink();
        let err = h
            .engine
            .execute(&item(&h.pkg), cb, Arc::new(AtomicBool::new(false)))
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::VerificationFailed(_)), "{err}");
        // Install directory removed, nothing recorded as installed.
        assert!(!h.engine.install_dir_for(&h.pkg, "1.0.0").exists());
        assert!(h.db.get_active_installation("demo").unwrap().is_none());
        let runs = h.db.list_verification_runs("demo").unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].outcome, VerificationOutcome::Failed);
        // Backup was created for the successful environment change and removed
        // when verification failed and the change was rolled back.
        let events = events.lock().unwrap();
        assert!(events
            .iter()
            .any(|e| matches!(e.state, InstallState::Failed)));
        assert!(h.platform.get_path(EnvScope::User).unwrap().is_empty());
        assert_eq!(
            h.platform.get_env_var(EnvScope::User, "DEMO_HOME").unwrap(),
            None
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn auto_verify_disabled_marks_unknown() {
        let h = harness(
            &[("tool.exe", b"binary")],
            vec!["{install_dir}/does-not-exist".into()],
        );
        // Rebuild options with auto_verify off.
        let dir = tempfile::tempdir().unwrap();
        let platform = Arc::new(InMemoryPlatform::new());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let env = Arc::new(EnvironmentService::new(
            platform.clone(),
            dir.path().join("b"),
        ));
        let verification = Arc::new(
            VerificationService::new(registry.clone(), db.clone(), platform.clone())
                .with_winget_checks(false),
        );
        let mut options =
            InstallEngineOptions::new(dir.path().join("tools"), dir.path().join("downloads"));
        options.auto_verify = false;
        let engine = InstallEngine::new(
            registry.clone(),
            db.clone(),
            platform.clone(),
            env,
            verification,
            Arc::new(DownloadService::with_defaults().unwrap()),
            options,
        );
        let mut pkg = h.pkg.clone();
        pkg.verification.files = vec!["{install_dir}/does-not-exist".into()];
        let pkg_file = dir.path().join("demo-package.json");
        std::fs::write(
            &pkg_file,
            serde_json::json!({ "packages": [&pkg] }).to_string(),
        )
        .unwrap();
        registry.load_package_file(&pkg_file).unwrap();
        let source_url = pkg.versions[0].assets[0].url.clone();
        let cache = engine.archive_cache_path(&pkg, "1.0.0", &source_url);
        std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
        let source = h.engine.archive_cache_path(&h.pkg, "1.0.0", &source_url);
        std::fs::copy(&source, &cache).unwrap();

        let result = engine
            .execute(
                &item(&pkg),
                event_sink().0,
                Arc::new(AtomicBool::new(false)),
            )
            .await
            .unwrap();
        assert_eq!(result.verification, Some(VerificationOutcome::Unknown));
        let inst = db.get_active_installation("demo").unwrap().unwrap();
        assert_eq!(inst.verification_status, "unknown");
        assert!(db.list_verification_runs("demo").unwrap().is_empty());
        assert!(platform.get_path(EnvScope::User).unwrap().len() == 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn updating_replaces_previous_dir_and_path_entry() {
        let h = harness(
            &[("tool.exe", b"binary")],
            vec!["{install_dir}/tool.exe".into()],
        );
        let cancel = Arc::new(AtomicBool::new(false));
        let first = h
            .engine
            .execute(&item(&h.pkg), event_sink().0, cancel.clone())
            .await
            .unwrap();
        let first_dir = PathBuf::from(&first.install_dir);
        assert!(first_dir.exists());

        // Add a second version that points at the same (cached) archive bytes.
        let mut pkg = h.pkg.clone();
        let mut second = pkg.versions[0].clone();
        second.version = "2.0.0".into();
        pkg.versions[0].is_default = false;
        second.is_default = true;
        pkg.versions.push(second);
        assert_eq!(pkg.versions.len(), 2);
        // Cache the v2 archive where the engine expects it.
        let url = pkg.versions[1].assets[0].url.clone();
        let source = h.engine.archive_cache_path(&h.pkg, "1.0.0", &url);
        let target = h.engine.archive_cache_path(&pkg, "2.0.0", &url);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&source, &target).unwrap();

        let mut v2_item = item(&pkg);
        v2_item.version = Some("2.0.0".into());
        let second_result = h
            .engine
            .execute_package(&v2_item, &pkg, event_sink().0, cancel)
            .await
            .unwrap();
        let second_dir = PathBuf::from(&second_result.install_dir);
        assert!(second_dir.ends_with(Path::new("demo").join("2.0.0")));
        assert!(second_dir.join("tool.exe").exists());
        assert!(!first_dir.exists(), "old version directory removed");
        let active = h.db.get_active_installation("demo").unwrap().unwrap();
        assert_eq!(active.version, "2.0.0");
        let path_entries = h.platform.get_path(EnvScope::User).unwrap();
        assert_eq!(
            path_entries,
            vec![second_dir.to_string_lossy().to_string()],
            "old PATH entry replaced by the new version directory"
        );
        assert_eq!(
            h.platform
                .get_env_var(EnvScope::User, "DEMO_HOME")
                .unwrap()
                .as_deref(),
            Some(second_dir.to_string_lossy().as_ref())
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancellation_before_start_emits_cancelled() {
        let h = harness(
            &[("tool.exe", b"binary")],
            vec!["{install_dir}/tool.exe".into()],
        );
        let (cb, events) = event_sink();
        let err = h
            .engine
            .execute(&item(&h.pkg), cb, Arc::new(AtomicBool::new(true)))
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Cancelled));
        assert!(!h.engine.install_dir_for(&h.pkg, "1.0.0").exists());
        let events = events.lock().unwrap();
        assert!(events
            .iter()
            .any(|e| matches!(e.state, InstallState::Cancelled)));
        assert!(h.db.list_installations(true).unwrap().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn uninstall_archive_removes_files_and_env() {
        let h = harness(
            &[("tool.exe", b"binary")],
            vec!["{install_dir}/tool.exe".into()],
        );
        let cancel = Arc::new(AtomicBool::new(false));
        let result = h
            .engine
            .execute(&item(&h.pkg), event_sink().0, cancel)
            .await
            .unwrap();
        let install_dir = PathBuf::from(&result.install_dir);
        assert!(install_dir.exists());
        assert_eq!(h.platform.get_path(EnvScope::User).unwrap().len(), 1);

        h.engine.uninstall("demo").await.unwrap();
        assert!(!install_dir.exists());
        assert!(
            !install_dir.parent().unwrap().exists(),
            "empty package dir removed"
        );
        assert!(h.platform.get_path(EnvScope::User).unwrap().is_empty());
        assert_eq!(
            h.platform.get_env_var(EnvScope::User, "DEMO_HOME").unwrap(),
            None
        );
        assert!(h.db.get_active_installation("demo").unwrap().is_none());
        let activities =
            h.db.list_activities(&crate::types::ActivityFilter::default())
                .unwrap();
        assert!(activities.iter().any(|a| a.kind == "uninstall"));
        // Uninstalling again reports NotFound.
        assert!(matches!(
            h.engine.uninstall("demo").await,
            Err(AppError::NotFound(_))
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn uninstall_refuses_directories_outside_install_root() {
        let h = harness(
            &[("tool.exe", b"binary")],
            vec!["{install_dir}/tool.exe".into()],
        );
        let outside = tempfile::tempdir().unwrap();
        let now = chrono::Utc::now();
        h.db.record_installation(&Installation {
            id: "evil".into(),
            package_id: PackageId::new("demo").unwrap(),
            version: "1.0.0".into(),
            method: "archive".into(),
            source: "catalogue".into(),
            install_dir: Some(outside.path().to_string_lossy().to_string()),
            detected_version: None,
            available_version: None,
            verification_status: "verified".into(),
            env_status: "applied".into(),
            is_active: true,
            installed_at: now,
            updated_at: now,
        })
        .unwrap();
        let err = h.engine.uninstall("demo").await.unwrap_err();
        assert!(matches!(err, AppError::Validation(_)), "{err}");
        assert!(outside.path().exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn invalid_version_or_package_errors() {
        let h = harness(&[("tool.exe", b"binary")], vec![]);
        let mut bad = item(&h.pkg);
        bad.package_id = PackageId::new("does-not-exist").unwrap();
        let err = h
            .engine
            .execute(&bad, event_sink().0, Arc::new(AtomicBool::new(false)))
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound(_)));

        let mut bad_version = item(&h.pkg);
        bad_version.version = Some("9.9.9".into());
        let err = h
            .engine
            .execute(
                &bad_version,
                event_sink().0,
                Arc::new(AtomicBool::new(false)),
            )
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound(_)));
    }

    #[test]
    fn engine_exposes_options_and_install_dir() {
        let h = harness(&[("tool.exe", b"binary")], vec![]);
        assert!(h.engine.options().auto_verify);
        let dir = h.engine.install_dir_for(&h.pkg, "2.0.0");
        assert!(dir.ends_with(Path::new("demo").join("2.0.0")));
        assert_eq!(
            h.engine.install_dir_for(&h.pkg, "1/2:3"),
            h.engine.options().install_root.join("demo").join("1_2_3")
        );
    }
}
