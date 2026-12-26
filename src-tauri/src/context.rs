//! Application context: owns the service graph and implements the operations
//! exposed through Tauri commands.
//!
//! Keeping the logic here (instead of inside `#[tauri::command]` functions)
//! means the whole command surface can be unit-tested with an
//! [`crate::platform::InMemoryPlatform`] and a temporary data directory.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::sync::broadcast;

use crate::error::{AppError, Result};
use crate::platform::{current_platform, Platform};
use crate::services::{
    DetectionService, DiscoveryService, DownloadConfig, DownloadService, EnvironmentService,
    InstallEngine, InstallEngineOptions, Planner, ProjectService, QueueService, RegistryService,
    VerificationService,
};
use crate::storage::{ConfigService, Database};
use crate::types::{
    Activity, ActivityFilter, AppConfig, AppConfigPatch, Architecture, ChangeType,
    DashboardSummary, DetectionResult, EnvBackupInfo, EnvChange, EnvMutation, EnvPreview, EnvScope,
    InstallDispatch, InstallRequest, InstallationPlan, InstalledPackageView, OsFamily,
    PackageCategory, PackageDefinition, PackageId, ProfileDefinition, ProjectActivation,
    ProjectConfig, ProjectScanResult, QueueEvent, QueueItemInfo, QueueSnapshot, RefreshResult,
    ReorderDirection, SearchResponse, SystemHealth, UpdateInfo, VerificationRun,
};
use crate::utils::version::compare_versions;

/// Shared application state managed by Tauri.
pub struct AppContext {
    data_dir: PathBuf,
    db_path: PathBuf,
    platform: Arc<dyn Platform>,
    registry: Arc<RegistryService>,
    db: Arc<Database>,
    config: Arc<ConfigService>,
    discovery: Arc<DiscoveryService>,
    detection: Arc<DetectionService>,
    verification: Arc<VerificationService>,
    environment: Arc<EnvironmentService>,
    download: Arc<DownloadService>,
    install: Arc<InstallEngine>,
    queue: Arc<QueueService>,
    projects: Arc<ProjectService>,
}

impl AppContext {
    /// Initialise the full service graph in `data_dir` using the real platform.
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        Self::with_platform(data_dir, current_platform())
    }

    /// Initialise the service graph with an explicit platform (tests).
    pub fn with_platform(data_dir: PathBuf, platform: Arc<dyn Platform>) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("devforge.db");
        let db = Arc::new(Database::new(&db_path)?);
        let config = Arc::new(ConfigService::load(&data_dir)?);
        let registry = Arc::new(RegistryService::load_embedded()?);
        let discovery = Arc::new(DiscoveryService::new(registry.clone()));
        let detection = Arc::new(DetectionService::new(
            registry.clone(),
            db.clone(),
            platform.clone(),
        ));
        let verification = Arc::new(VerificationService::new(
            registry.clone(),
            db.clone(),
            platform.clone(),
        ));
        let environment = Arc::new(EnvironmentService::new(
            platform.clone(),
            data_dir.join("env_backups"),
        ));

        let cfg = config.get();
        let download = Arc::new(DownloadService::new(DownloadConfig::new(
            (!cfg.proxy_url.trim().is_empty()).then(|| cfg.proxy_url.clone()),
            cfg.concurrent_downloads,
        ))?);
        let options = engine_options_from_config(&cfg, &data_dir);
        let install = Arc::new(InstallEngine::new(
            registry.clone(),
            db.clone(),
            platform.clone(),
            environment.clone(),
            verification.clone(),
            download.clone(),
            options,
        ));
        let queue = Arc::new(QueueService::new(db.clone(), install.clone()));
        let projects = Arc::new(ProjectService::new(&data_dir, registry.clone(), db.clone()));

        Ok(Self {
            data_dir,
            db_path,
            platform,
            registry,
            db,
            config,
            discovery,
            detection,
            verification,
            environment,
            download,
            install,
            queue,
            projects,
        })
    }

    // ---------------------------------------------------------------------
    // Accessors
    // ---------------------------------------------------------------------

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn platform(&self) -> &Arc<dyn Platform> {
        &self.platform
    }

    pub fn registry(&self) -> &Arc<RegistryService> {
        &self.registry
    }

    pub fn db(&self) -> &Arc<Database> {
        &self.db
    }

    pub fn config(&self) -> &Arc<ConfigService> {
        &self.config
    }

    pub fn discovery(&self) -> &Arc<DiscoveryService> {
        &self.discovery
    }

    pub fn detection(&self) -> &Arc<DetectionService> {
        &self.detection
    }

    pub fn verification(&self) -> &Arc<VerificationService> {
        &self.verification
    }

    pub fn environment(&self) -> &Arc<EnvironmentService> {
        &self.environment
    }

    pub fn download(&self) -> &Arc<DownloadService> {
        &self.download
    }

    pub fn install(&self) -> &Arc<InstallEngine> {
        &self.install
    }

    pub fn queue(&self) -> &Arc<QueueService> {
        &self.queue
    }

    pub fn projects(&self) -> &Arc<ProjectService> {
        &self.projects
    }

    /// Effective install root (mirrors the install engine's option fallback).
    fn install_root(&self) -> PathBuf {
        let cfg = self.config.get();
        if cfg.install_dir.as_os_str().is_empty() {
            self.data_dir.join("tools")
        } else {
            cfg.install_dir
        }
    }

    /// Subscribe to queue progress/snapshot events.
    pub fn subscribe_queue(&self) -> broadcast::Receiver<QueueEvent> {
        self.queue.subscribe()
    }

    /// Run the queue worker loop until the process exits.
    pub async fn run_queue(self: Arc<Self>) {
        self.queue.clone().run().await;
    }

    // ---------------------------------------------------------------------
    // Catalogue / discovery
    // ---------------------------------------------------------------------

    pub fn search(&self, query: &str, category: Option<PackageCategory>) -> Result<SearchResponse> {
        self.discovery.search_filtered(query, category)
    }

    pub fn refresh_catalogue(&self) -> Result<RefreshResult> {
        let result = self.discovery.refresh()?;
        self.detection.invalidate_all();
        Ok(result)
    }

    pub fn package(&self, id: &str) -> Option<PackageDefinition> {
        self.discovery.get_package(id)
    }

    pub fn profiles(&self) -> Vec<ProfileDefinition> {
        self.registry.profiles()
    }

    pub fn profile(&self, id: &str) -> Result<ProfileDefinition> {
        self.registry
            .profile(id)
            .ok_or_else(|| AppError::NotFound(format!("profile '{id}' not found")))
    }

    /// Plan installing every package of a profile in one go.
    pub fn profile_plan(
        &self,
        profile_id: &str,
        include_optional: bool,
    ) -> Result<InstallationPlan> {
        let profile = self.profile(profile_id)?;
        let requests: Vec<InstallRequest> = profile
            .packages
            .iter()
            .filter(|p| include_optional || !p.optional)
            .map(|p| InstallRequest {
                package_id: p.package_id.clone(),
                version: None,
            })
            .collect();
        if requests.is_empty() {
            return Err(AppError::Validation(format!(
                "profile '{}' has no selected packages",
                profile.name
            )));
        }
        self.plan(requests)
    }

    // ---------------------------------------------------------------------
    // Planning & installation
    // ---------------------------------------------------------------------

    /// Build an installation plan using the currently active installations as
    /// the "installed" baseline.
    pub fn plan(&self, requests: Vec<InstallRequest>) -> Result<InstallationPlan> {
        let cfg = self.config.get();
        let planner = Planner::new(self.registry.clone(), cfg.install_dir.clone());
        let installed: HashMap<String, String> = self
            .db
            .list_installations(true)?
            .into_iter()
            .map(|inst| (inst.package_id.to_string(), inst.version))
            .collect();
        planner.plan_with_installed(requests, |id| installed.get(id).cloned())
    }

    /// Enqueue every executable step of a plan.
    pub fn execute_plan(&self, plan: &InstallationPlan) -> Result<Vec<QueueItemInfo>> {
        if !plan.errors.is_empty() {
            return Err(AppError::Validation(plan.errors.join("; ")));
        }
        if plan
            .steps
            .iter()
            .all(|s| s.action == crate::types::PlanAction::Skip)
        {
            return Err(AppError::Validation(
                "every package in this plan is already installed at the requested version".into(),
            ));
        }
        self.queue.enqueue_plan(plan)
    }

    /// Plan and enqueue a single package installation in one call.
    pub fn dispatch_install(
        &self,
        package_id: &str,
        version: Option<String>,
    ) -> Result<InstallDispatch> {
        let id = PackageId::new(package_id.to_string())?;
        let plan = self.plan(vec![InstallRequest {
            package_id: id,
            version: version.filter(|v| !v.trim().is_empty()),
        }])?;
        if !plan.errors.is_empty() {
            return Err(AppError::Validation(plan.errors.join("; ")));
        }
        let items = self.queue.enqueue_plan(&plan)?;
        Ok(InstallDispatch { plan, items })
    }

    pub async fn uninstall(&self, package_id: &str) -> Result<()> {
        self.install.uninstall(package_id).await?;
        self.detection.invalidate(package_id);
        Ok(())
    }

    pub fn verify(&self, package_id: &str) -> Result<VerificationRun> {
        self.verification.verify(package_id)
    }

    pub fn verification_runs(&self, package_id: &str) -> Result<Vec<VerificationRun>> {
        self.db.list_verification_runs(package_id)
    }

    // ---------------------------------------------------------------------
    // Installed packages, updates, system & dashboard
    // ---------------------------------------------------------------------

    /// Active installations enriched with catalogue metadata. When
    /// `refresh_detection` is true the detection service re-checks each package.
    pub fn installed(&self, refresh_detection: bool) -> Result<Vec<InstalledPackageView>> {
        let installations = self.db.list_installations(true)?;
        let mut views = Vec::with_capacity(installations.len());
        for installation in installations {
            let pkg = self.registry.get(installation.package_id.as_str());
            let latest_version = pkg
                .as_ref()
                .and_then(|p| p.default_version())
                .map(|v| v.version.clone());
            let update_available = latest_version.as_deref().is_some_and(|latest| {
                compare_versions(latest, &installation.version) == Ordering::Greater
            });
            let (name, description, category) = match &pkg {
                Some(p) => (
                    p.name.clone(),
                    p.description.clone(),
                    p.category.label().to_string(),
                ),
                None => (
                    installation.package_id.to_string(),
                    String::new(),
                    "unknown".to_string(),
                ),
            };
            let detection = match (&pkg, refresh_detection) {
                (Some(p), true) => Some(self.detection.detect(p)?),
                _ => None,
            };
            views.push(InstalledPackageView {
                installation,
                name,
                description,
                category,
                latest_version,
                update_available,
                detection,
            });
        }
        Ok(views)
    }

    /// Installed packages that have a newer version in the catalogue.
    pub fn updates(&self) -> Result<Vec<UpdateInfo>> {
        let mut updates = Vec::new();
        for inst in self.db.list_installations(true)? {
            let Some(pkg) = self.registry.get(inst.package_id.as_str()) else {
                continue;
            };
            let Some(latest) = pkg.default_version() else {
                continue;
            };
            if compare_versions(&latest.version, &inst.version) == Ordering::Greater {
                updates.push(UpdateInfo {
                    package_id: pkg.id.clone(),
                    name: pkg.name.clone(),
                    installed_version: inst.version.clone(),
                    latest_version: latest.version.clone(),
                });
            }
        }
        updates.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        });
        Ok(updates)
    }

    pub fn health(&self) -> SystemHealth {
        let cfg = self.config.get();
        SystemHealth {
            os: OsFamily::current().label().to_string(),
            os_version: self.platform.os_version(),
            arch: arch_label(Architecture::current()).to_string(),
            is_admin: self.platform.is_admin(),
            data_dir: self.data_dir.to_string_lossy().to_string(),
            install_dir: cfg.install_dir.to_string_lossy().to_string(),
            db_path: self.db_path.to_string_lossy().to_string(),
            catalogue_packages: self.registry.package_count(),
            catalogue_profiles: self.registry.profile_count(),
        }
    }

    pub fn dashboard(&self) -> Result<DashboardSummary> {
        let installed = self.installed(false)?;
        let installed_count = installed.len();
        let verified_count = installed
            .iter()
            .filter(|v| v.installation.verification_status == "verified")
            .count();
        let updates = self.updates()?;
        let (queue_pending, queue_running, queue_failed) = self.db.queue_counts()?;
        let recent_activities = self.db.list_activities(&ActivityFilter {
            limit: Some(12),
            ..Default::default()
        })?;
        let recent_installs = installed.into_iter().take(6).collect();
        Ok(DashboardSummary {
            installed_count,
            verified_count,
            updates_available: updates.len(),
            queue_pending,
            queue_running,
            queue_failed,
            recent_activities,
            recent_installs,
            updates,
            system: self.health(),
        })
    }

    // ---------------------------------------------------------------------
    // Detection
    // ---------------------------------------------------------------------

    pub fn detect(&self, package_id: &str) -> Result<DetectionResult> {
        self.detection.detect_id(package_id)
    }

    pub fn detect_all(&self) -> Vec<DetectionResult> {
        self.detection
            .detect_all()
            .into_iter()
            .map(|(_, result)| result)
            .collect()
    }

    // ---------------------------------------------------------------------
    // Environment
    // ---------------------------------------------------------------------

    pub fn preview_environment(&self, mutations: Vec<EnvMutation>) -> Result<EnvPreview> {
        self.environment.preview(mutations)
    }

    pub fn apply_environment(&self, mutations: Vec<EnvMutation>) -> Result<EnvPreview> {
        let preview = self.environment.apply(mutations)?;
        if !preview.changes.is_empty() {
            let summary = preview
                .changes
                .iter()
                .take(5)
                .map(describe_change)
                .collect::<Vec<_>>()
                .join("; ");
            let _ = self.db.add_activity(&Activity {
                id: uuid::Uuid::new_v4().to_string(),
                kind: "env".to_string(),
                level: "info".to_string(),
                title: format!(
                    "Updated environment ({} change{})",
                    preview.changes.len(),
                    if preview.changes.len() == 1 { "" } else { "s" }
                ),
                message: Some(summary),
                package_id: None,
                created_at: chrono::Utc::now(),
            });
            // Environment changes can alter command probes.
            self.detection.invalidate_all();
        }
        Ok(preview)
    }

    pub fn revert_environment(&self, backup_id: &str) -> Result<()> {
        self.environment.revert(backup_id)?;
        let _ = self.db.add_activity(&Activity {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "env".to_string(),
            level: "info".to_string(),
            title: "Reverted environment backup".to_string(),
            message: Some(format!("Restored backup {backup_id}")),
            package_id: None,
            created_at: chrono::Utc::now(),
        });
        self.detection.invalidate_all();
        Ok(())
    }

    pub fn env_backups(&self) -> Result<Vec<EnvBackupInfo>> {
        self.environment.list_backups()
    }

    pub fn env_get_path(&self, scope: EnvScope) -> Result<Vec<String>> {
        self.environment.get_path(scope)
    }

    pub fn env_get_variable(&self, scope: EnvScope, name: &str) -> Result<Option<String>> {
        self.environment.get_variable(scope, name)
    }

    pub fn env_set_variable(&self, scope: EnvScope, name: &str, value: &str) -> Result<EnvPreview> {
        self.apply_environment(vec![EnvMutation::SetVariable {
            scope,
            name: name.to_string(),
            value: value.to_string(),
        }])
    }

    pub fn env_remove_variable(&self, scope: EnvScope, name: &str) -> Result<EnvPreview> {
        self.apply_environment(vec![EnvMutation::RemoveVariable {
            scope,
            name: name.to_string(),
        }])
    }

    // ---------------------------------------------------------------------
    // Settings
    // ---------------------------------------------------------------------

    pub fn settings(&self) -> AppConfig {
        self.config.get()
    }

    /// Apply a settings patch, persist it and reconfigure the install engine.
    /// (Proxy changes take effect after the next launch because the HTTP
    /// client is built once at startup.)
    pub fn update_settings(&self, patch: AppConfigPatch) -> Result<AppConfig> {
        let cfg = self.config.update(patch)?;
        self.install
            .set_options(engine_options_from_config(&cfg, &self.data_dir));
        self.detection.invalidate_all();
        self.discovery.clear_cache();
        Ok(cfg)
    }

    /// Restore default settings rooted at this app's data directory.
    pub fn reset_settings(&self) -> Result<AppConfig> {
        let mut cfg = AppConfig {
            install_dir: self.data_dir.join("tools"),
            download_dir: self.data_dir.join("downloads"),
            ..AppConfig::default()
        };
        cfg.sanitize();
        let cfg = self.config.replace(cfg)?;
        self.install
            .set_options(engine_options_from_config(&cfg, &self.data_dir));
        self.detection.invalidate_all();
        self.discovery.clear_cache();
        Ok(cfg)
    }

    // ---------------------------------------------------------------------
    // Queue convenience wrappers
    // ---------------------------------------------------------------------

    pub fn queue_snapshot(&self) -> Result<QueueSnapshot> {
        self.queue.snapshot()
    }

    pub fn queue_reorder(&self, item_id: &str, direction: ReorderDirection) -> Result<()> {
        self.queue.reorder(item_id, direction)
    }

    // ---------------------------------------------------------------------
    // Projects (version pinning & activation scripts)
    // ---------------------------------------------------------------------

    pub fn list_projects(&self) -> Result<Vec<ProjectConfig>> {
        self.projects.list_projects()
    }

    pub fn project(&self, id: &str) -> Result<ProjectConfig> {
        self.projects.get_project(id)
    }

    pub fn scan_project(&self, path: &Path) -> Result<ProjectScanResult> {
        self.projects.scan(path)
    }

    pub fn create_project(&self, name: &str, path: &Path) -> Result<ProjectConfig> {
        let project = self.projects.create_project(name, path)?;
        self.record_project_activity("Created project", &project, None);
        Ok(project)
    }

    pub fn delete_project(&self, id: &str) -> Result<()> {
        let project = self.projects.get_project(id)?;
        self.projects.delete_project(id)?;
        self.record_project_activity("Removed project", &project, None);
        Ok(())
    }

    pub fn pin_project_version(
        &self,
        id: &str,
        package_id: &str,
        version: &str,
    ) -> Result<ProjectConfig> {
        self.projects.pin_version(id, package_id, version)
    }

    pub fn unpin_project_version(&self, id: &str, package_id: &str) -> Result<ProjectConfig> {
        self.projects.unpin_version(id, package_id)
    }

    /// Plan installing all pinned packages at their pinned versions.
    pub fn project_plan(&self, id: &str) -> Result<InstallationPlan> {
        let project = self.projects.get_project(id)?;
        let requests = self.projects.plan_requests(id)?;
        if requests.is_empty() {
            return Err(AppError::Validation(format!(
                "project '{}' has no pinned tools yet",
                project.name
            )));
        }
        self.plan(requests)
    }

    pub fn project_activation_preview(&self, id: &str) -> Result<ProjectActivation> {
        self.projects.preview_activation(id, &self.install_root())
    }

    pub fn generate_project_scripts(&self, id: &str) -> Result<ProjectActivation> {
        let project = self.projects.get_project(id)?;
        let activation = self
            .projects
            .generate_scripts(&project.id, &self.install_root())?;
        let summary = activation
            .scripts
            .iter()
            .map(|s| s.path.to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("; ");
        self.record_project_activity("Generated activation scripts", &project, Some(summary));
        Ok(activation)
    }

    fn record_project_activity(&self, verb: &str, project: &ProjectConfig, detail: Option<String>) {
        let _ = self.db.add_activity(&Activity {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "project".to_string(),
            level: "info".to_string(),
            title: format!("{verb}: {}", project.name),
            message: detail,
            package_id: None,
            created_at: chrono::Utc::now(),
        });
    }

    // ---------------------------------------------------------------------
    // History
    // ---------------------------------------------------------------------

    pub fn history(&self, filter: Option<ActivityFilter>) -> Result<Vec<Activity>> {
        self.db.list_activities(&filter.unwrap_or_default())
    }

    pub fn clear_history(&self) -> Result<usize> {
        self.db.clear_activities()
    }
}

/// Options for [`InstallEngine`] derived from the persisted configuration.
pub fn engine_options_from_config(cfg: &AppConfig, data_dir: &Path) -> InstallEngineOptions {
    let install_root = if cfg.install_dir.as_os_str().is_empty() {
        data_dir.join("tools")
    } else {
        cfg.install_dir.clone()
    };
    let download_dir = if cfg.download_dir.as_os_str().is_empty() {
        data_dir.join("downloads")
    } else {
        cfg.download_dir.clone()
    };
    InstallEngineOptions::new(install_root, download_dir)
        .with_env(cfg.env_scope, cfg.path_strategy)
        .with_auto_verify(cfg.auto_verify)
}

fn arch_label(arch: Architecture) -> &'static str {
    match arch {
        Architecture::X64 => "x64",
        Architecture::X86 => "x86",
        Architecture::Arm64 => "arm64",
    }
}

fn describe_change(change: &EnvChange) -> String {
    let kind = match change.change_type {
        ChangeType::Added => "added",
        ChangeType::Modified => "modified",
        ChangeType::Removed => "removed",
        ChangeType::Unchanged => "unchanged",
    };
    format!("{kind} {} [{}]", change.name, change.scope.label())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::InMemoryPlatform;
    use crate::types::{EnvScope, Installation, PathStrategy, PlanAction, Theme};

    fn context() -> (Arc<AppContext>, tempfile::TempDir, Arc<InMemoryPlatform>) {
        let dir = tempfile::tempdir().unwrap();
        let platform = Arc::new(InMemoryPlatform::new().with_admin(true));
        let ctx = AppContext::with_platform(dir.path().to_path_buf(), platform.clone()).unwrap();
        (Arc::new(ctx), dir, platform)
    }

    fn record_installed(ctx: &AppContext, id: &str, version: &str, status: &str) {
        let now = chrono::Utc::now();
        ctx.db()
            .record_installation(&Installation {
                id: uuid::Uuid::new_v4().to_string(),
                package_id: PackageId::new(id).unwrap(),
                version: version.to_string(),
                method: "archive".to_string(),
                source: "catalogue".to_string(),
                install_dir: Some(
                    ctx.data_dir()
                        .join("tools")
                        .join(id)
                        .join(version)
                        .to_string_lossy()
                        .to_string(),
                ),
                detected_version: Some(version.to_string()),
                available_version: None,
                verification_status: status.to_string(),
                env_status: "applied".to_string(),
                is_active: true,
                installed_at: now,
                updated_at: now,
            })
            .unwrap();
    }

    #[test]
    fn context_defaults_are_rooted_in_data_dir() {
        let (ctx, dir, _) = context();
        let cfg = ctx.settings();
        assert_eq!(cfg.install_dir, dir.path().join("tools"));
        assert_eq!(cfg.download_dir, dir.path().join("downloads"));
        assert_eq!(
            ctx.install().options().install_root,
            dir.path().join("tools")
        );
        assert!(dir.path().join("config.json").exists());
        assert!(dir.path().join("devforge.db").exists());
        let health = ctx.health();
        assert_eq!(health.os, OsFamily::current().label());
        assert!(health.is_admin);
        assert_eq!(health.catalogue_packages, ctx.registry().package_count());
        assert_eq!(health.data_dir, dir.path().to_string_lossy());
    }

    #[test]
    fn search_refresh_and_profiles_work() {
        let (ctx, _dir, _) = context();
        let response = ctx.search("ripgrep", None).unwrap();
        assert_eq!(response.total, 1);
        assert_eq!(response.results[0].package.id.as_str(), "ripgrep");
        assert!(!response.cached);
        assert!(ctx.search("ripgrep", None).unwrap().cached);
        // Empty query lists all compatible packages.
        let all = ctx.search("", None).unwrap();
        assert!(all.total >= 10);
        // Category filter.
        let runtimes = ctx.search("", Some(PackageCategory::Runtime)).unwrap();
        assert!(runtimes
            .results
            .iter()
            .all(|r| r.package.category == PackageCategory::Runtime));
        assert!(ctx.package("rg").is_some(), "alias lookup works");
        assert!(ctx.package("definitely-missing").is_none());

        let refresh = ctx.refresh_catalogue().unwrap();
        assert_eq!(refresh.packages_loaded, ctx.registry().package_count());
        assert!(refresh.profiles_loaded >= 1);
        assert!(!ctx.search("ripgrep", None).unwrap().cached);

        let profiles = ctx.profiles();
        assert!(!profiles.is_empty());
        assert!(ctx.profile("missing-profile").is_err());
    }

    #[test]
    fn profile_plan_filters_optional_packages() {
        let (ctx, _dir, _) = context();
        let profile = ctx
            .profiles()
            .into_iter()
            .find(|p| p.packages.iter().any(|x| x.optional))
            .expect("catalogue has a profile with optional packages");
        let required: Vec<_> = profile
            .packages
            .iter()
            .filter(|p| !p.optional)
            .map(|p| p.package_id.to_string())
            .collect();
        let optional = profile.packages.iter().any(|p| p.optional);

        let plan = ctx.profile_plan(&profile.id, false).unwrap();
        let step_ids: Vec<String> = plan
            .steps
            .iter()
            .map(|s| s.package_id.to_string())
            .collect();
        for id in &required {
            assert!(
                step_ids.contains(id),
                "missing required {id} in {step_ids:?}"
            );
        }

        // Including optionals adds those packages too.
        let plan_all = ctx.profile_plan(&profile.id, optional).unwrap();
        assert!(plan_all.steps.len() >= plan.steps.len());
    }

    #[test]
    fn plan_uses_installed_versions_and_plans_updates() {
        let (ctx, _dir, _) = context();
        record_installed(&ctx, "ripgrep", "15.0.0", "verified");
        let plan = ctx
            .plan(vec![InstallRequest {
                package_id: PackageId::new("ripgrep").unwrap(),
                version: None,
            }])
            .unwrap();
        let step = &plan.steps[0];
        assert_eq!(step.action, PlanAction::Update);
        assert_eq!(step.version.as_deref(), Some("16.0.0"));
        assert_eq!(step.already_installed_version.as_deref(), Some("15.0.0"));

        // Same version skips.
        let (ctx, _dir2, _) = context();
        record_installed(&ctx, "ripgrep", "16.0.0", "verified");
        let plan = ctx
            .plan(vec![InstallRequest {
                package_id: PackageId::new("ripgrep").unwrap(),
                version: Some("16.0.0".into()),
            }])
            .unwrap();
        assert_eq!(plan.steps[0].action, PlanAction::Skip);

        // Unknown package is reported as a plan error and rejected on execute.
        let mut bad = plan.clone();
        bad.errors.push("boom".into());
        assert!(matches!(
            ctx.execute_plan(&bad),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn execute_plan_queues_only_executable_steps_and_rejects_all_skip() {
        let (ctx, _dir, _) = context();
        record_installed(&ctx, "ripgrep", "16.0.0", "verified");
        let plan = ctx
            .plan(vec![InstallRequest {
                package_id: PackageId::new("ripgrep").unwrap(),
                version: None,
            }])
            .unwrap();
        assert_eq!(plan.steps[0].action, PlanAction::Skip);
        assert!(matches!(
            ctx.execute_plan(&plan),
            Err(AppError::Validation(_))
        ));
        assert!(ctx.queue_snapshot().unwrap().items.is_empty());

        let dispatch = ctx.dispatch_install("fd", None).unwrap();
        assert_eq!(dispatch.items.len(), 1);
        assert_eq!(dispatch.items[0].package_id.as_str(), "fd");
        assert_eq!(dispatch.plan.steps[0].package_id.as_str(), "fd");
        let snapshot = ctx.queue_snapshot().unwrap();
        assert_eq!(snapshot.items.len(), 1);
        assert!(snapshot.running_item_id.is_none());
        // Dispatching the same pending package again returns the same item.
        let again = ctx.dispatch_install("fd", None).unwrap();
        assert!(again.items.is_empty(), "deduplicated against pending item");
        assert_eq!(ctx.queue_snapshot().unwrap().items.len(), 1);
    }

    #[test]
    fn installed_updates_and_dashboard_aggregate() {
        let (ctx, _dir, _) = context();
        record_installed(&ctx, "ripgrep", "15.0.0", "verified");
        record_installed(&ctx, "fd", "10.5.2", "failed");
        record_installed(&ctx, "unknown-pkg", "1.0.0", "verified");
        record_installed(&ctx, "ripgrep", "16.0.0", "verified");

        let views = ctx.installed(false).unwrap();
        assert_eq!(views.len(), 3);
        let rg = views
            .iter()
            .find(|v| v.installation.package_id.as_str() == "ripgrep")
            .unwrap();
        assert_eq!(rg.installation.version, "16.0.0");
        assert!(!rg.update_available);
        assert_eq!(rg.latest_version.as_deref(), Some("16.0.0"));
        assert!(rg.detection.is_none());
        let unknown = views
            .iter()
            .find(|v| v.installation.package_id.as_str() == "unknown-pkg")
            .unwrap();
        assert_eq!(unknown.name, "unknown-pkg");

        // Everything is at the latest version.
        assert!(ctx.updates().unwrap().is_empty());

        // Make an update available by rewriting the installation with an older version.
        let mut inst = ctx.db().get_active_installation("fd").unwrap().unwrap();
        inst.version = "9.0.0".into();
        ctx.db().update_installation(&inst).unwrap();
        let updates = ctx.updates().unwrap();
        assert_eq!(updates.len(), 1);
        let fd = updates
            .iter()
            .find(|u| u.package_id.as_str() == "fd")
            .unwrap();
        assert_eq!(fd.installed_version, "9.0.0");
        assert_eq!(fd.latest_version, "10.5.2");

        let summary = ctx.dashboard().unwrap();
        assert_eq!(summary.installed_count, 3);
        assert_eq!(summary.verified_count, 2);
        assert_eq!(summary.updates_available, 1);
        assert_eq!(summary.queue_pending, 0);
        assert_eq!(summary.recent_installs.len(), 3);
        assert_eq!(
            summary.system.catalogue_packages,
            ctx.registry().package_count()
        );

        // Refresh detection adds a detection result for every catalogue package.
        let views = ctx.installed(true).unwrap();
        for view in &views {
            if ctx
                .registry()
                .get(view.installation.package_id.as_str())
                .is_some()
            {
                assert!(
                    view.detection.is_some(),
                    "missing detection for {}",
                    view.installation.package_id
                );
            } else {
                assert!(view.detection.is_none());
            }
        }
    }

    #[test]
    fn resolve_installed_detection_recognises_database_installation() {
        let (ctx, _dir, _) = context();
        record_installed(&ctx, "ripgrep", "16.0.0", "verified");
        let result = ctx.detect("ripgrep").unwrap();
        assert!(result.installed);
        assert_eq!(result.version.as_deref(), Some("16.0.0"));
        assert!(matches!(
            ctx.detect("missing-pkg"),
            Err(AppError::NotFound(_))
        ));
        let all = ctx.detect_all();
        assert_eq!(all.len(), ctx.registry().package_count());
        assert!(all
            .iter()
            .any(|r| r.package_id.as_str() == "ripgrep" && r.installed));
    }

    #[test]
    fn settings_update_reconfigures_engine_and_reset_restores() {
        let (ctx, dir, _) = context();
        let custom = dir.path().join("custom-tools");
        let updated = ctx
            .update_settings(AppConfigPatch {
                theme: Some(Theme::Light),
                install_dir: Some(custom.clone()),
                env_scope: Some(EnvScope::System),
                path_strategy: Some(PathStrategy::Prepend),
                auto_verify: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(updated.theme, Theme::Light);
        let opts = ctx.install().options();
        assert_eq!(opts.install_root, custom);
        assert_eq!(opts.env_scope, EnvScope::System);
        assert_eq!(opts.path_strategy, PathStrategy::Prepend);
        assert!(!opts.auto_verify);
        assert_eq!(ctx.health().install_dir, custom.to_string_lossy());
        // Persisted across reloads.
        let reloaded = ConfigService::load(dir.path()).unwrap();
        assert_eq!(reloaded.get().theme, Theme::Light);

        let reset = ctx.reset_settings().unwrap();
        assert_eq!(reset.theme, Theme::System);
        assert_eq!(reset.install_dir, dir.path().join("tools"));
        assert!(ctx.install().options().auto_verify);
    }

    #[test]
    fn environment_wrappers_record_activity_and_support_revert() {
        let (ctx, _dir, _) = context();
        let mutations = vec![
            EnvMutation::AddPath {
                scope: EnvScope::User,
                entries: vec!["/opt/tools/bin".into()],
                strategy: Some(PathStrategy::Append),
            },
            EnvMutation::SetVariable {
                scope: EnvScope::User,
                name: "DEVFORGE_TEST_VAR".into(),
                value: "hello".into(),
            },
        ];
        let preview = ctx.preview_environment(mutations.clone()).unwrap();
        assert_eq!(preview.changes.len(), 2);
        assert!(ctx.env_get_path(EnvScope::User).unwrap().is_empty());

        let applied = ctx.apply_environment(mutations).unwrap();
        assert_eq!(applied.outcome, crate::types::PreviewOutcome::Applied);
        assert_eq!(
            ctx.env_get_path(EnvScope::User).unwrap(),
            vec!["/opt/tools/bin"]
        );
        assert_eq!(
            ctx.env_get_variable(EnvScope::User, "DEVFORGE_TEST_VAR")
                .unwrap()
                .as_deref(),
            Some("hello")
        );
        let backups = ctx.env_backups().unwrap();
        assert_eq!(backups.len(), 1);

        let history = ctx.history(None).unwrap();
        assert!(history
            .iter()
            .any(|a| a.kind == "env" && a.title.contains("Updated environment")));

        ctx.revert_environment(&backups[0].id).unwrap();
        assert!(ctx.env_get_path(EnvScope::User).unwrap().is_empty());
        assert!(ctx
            .env_get_variable(EnvScope::User, "DEVFORGE_TEST_VAR")
            .unwrap()
            .is_none());
        assert!(ctx.env_backups().unwrap().is_empty());
        let history = ctx.history(None).unwrap();
        assert!(history
            .iter()
            .any(|a| a.title.contains("Reverted environment")));

        // Convenience single-variable helpers.
        ctx.env_set_variable(EnvScope::User, "DEVFORGE_ONE", "1")
            .unwrap();
        assert_eq!(
            ctx.env_get_variable(EnvScope::User, "DEVFORGE_ONE")
                .unwrap()
                .as_deref(),
            Some("1")
        );
        ctx.env_remove_variable(EnvScope::User, "DEVFORGE_ONE")
            .unwrap();
        assert!(ctx
            .env_get_variable(EnvScope::User, "DEVFORGE_ONE")
            .unwrap()
            .is_none());
        assert!(ctx
            .env_set_variable(EnvScope::User, "bad name", "x")
            .is_err());
    }

    #[test]
    fn history_filter_and_clear() {
        let (ctx, _dir, _) = context();
        for (kind, title) in [("install", "Installed fd"), ("error", "Failed bat")] {
            ctx.db()
                .add_activity(&Activity {
                    id: uuid::Uuid::new_v4().to_string(),
                    kind: kind.into(),
                    level: "info".into(),
                    title: title.into(),
                    message: None,
                    package_id: None,
                    created_at: chrono::Utc::now(),
                })
                .unwrap();
        }
        let filter = ActivityFilter {
            kind: Some("error".into()),
            ..Default::default()
        };
        let rows = ctx.history(Some(filter)).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Failed bat");
        assert_eq!(ctx.clear_history().unwrap(), 2);
        assert!(ctx.history(None).unwrap().is_empty());
    }

    #[test]
    fn queue_wrappers_delegate() {
        let (ctx, _dir, _) = context();
        let a = ctx
            .queue()
            .enqueue_package(PackageId::new("ripgrep").unwrap(), None)
            .unwrap();
        let b = ctx
            .queue()
            .enqueue_package(PackageId::new("fd").unwrap(), None)
            .unwrap();
        let before: Vec<String> = ctx
            .queue_snapshot()
            .unwrap()
            .items
            .iter()
            .map(|i| i.package_id.to_string())
            .collect();
        assert_eq!(before, vec!["ripgrep", "fd"]);
        ctx.queue_reorder(&b.id, ReorderDirection::Up).unwrap();
        let after: Vec<String> = ctx
            .queue_snapshot()
            .unwrap()
            .items
            .iter()
            .map(|i| i.package_id.to_string())
            .collect();
        assert_eq!(after, vec!["fd", "ripgrep"]);
        ctx.queue().remove(&a.id).unwrap();
        ctx.queue().pause().unwrap();
        assert!(ctx.queue_snapshot().unwrap().paused);
    }

    #[test]
    fn project_workflow_creates_scans_pins_plans_and_generates_scripts() {
        let (ctx, dir, _) = context();
        let project_path = dir.path().join("sample-app");
        std::fs::create_dir_all(&project_path).unwrap();
        std::fs::write(project_path.join(".nvmrc"), "v26\n").unwrap();
        std::fs::write(project_path.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();

        let scan = ctx.scan_project(&project_path).unwrap();
        assert_eq!(scan.name, "sample-app");
        let node = scan
            .suggestions
            .iter()
            .find(|s| s.package_id == "nodejs")
            .unwrap();
        assert_eq!(node.resolved_version.as_deref(), Some("26.15.1"));
        assert!(scan.suggestions.iter().any(|s| s.package_id == "rust"));

        let project = ctx.create_project("", &project_path).unwrap();
        assert_eq!(project.name, "sample-app");
        assert_eq!(ctx.list_projects().unwrap().len(), 1);
        assert_eq!(ctx.project(&project.id).unwrap().id, project.id);
        assert!(ctx.project("missing").is_err());

        // Empty pins cannot be planned.
        let err = ctx.project_plan(&project.id).unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));
        assert!(err.to_string().contains("no pinned tools"));

        let pinned = ctx
            .pin_project_version(&project.id, "nodejs", "26.15.1")
            .unwrap();
        assert_eq!(
            pinned.pinned_versions.get("nodejs").map(String::as_str),
            Some("26.15.1")
        );
        let pinned = ctx
            .pin_project_version(&project.id, "ripgrep", "16.0.0")
            .unwrap();
        assert_eq!(pinned.pinned_versions.len(), 2);

        let plan = ctx.project_plan(&project.id).unwrap();
        assert_eq!(plan.steps.len(), 2);
        assert!(plan
            .steps
            .iter()
            .any(|s| s.package_id.as_str() == "nodejs" && s.version.as_deref() == Some("26.15.1")));

        // Preview does not write scripts; generation writes both files and logs activity.
        let preview = ctx.project_activation_preview(&project.id).unwrap();
        assert_eq!(preview.scripts.len(), 2);
        assert!(preview.scripts.iter().all(|s| !s.path.exists()));
        let generated = ctx.generate_project_scripts(&project.id).unwrap();
        assert!(generated.scripts.iter().all(|s| s.path.exists()));
        assert!(generated
            .scripts
            .iter()
            .all(|s| s.path.starts_with(project.path.join(".devforge"))));
        assert!(generated
            .warnings
            .iter()
            .any(|w| w.contains("nodejs") && w.contains("not installed yet")));

        let history = ctx.history(None).unwrap();
        assert!(history.iter().any(|a| a.kind == "project"
            && a.title.contains("Created project")
            && a.title.contains("sample-app")));
        assert!(history
            .iter()
            .any(|a| a.kind == "project" && a.title.contains("Generated activation scripts")));

        let unpinned = ctx.unpin_project_version(&project.id, "ripgrep").unwrap();
        assert_eq!(unpinned.pinned_versions.len(), 1);
        ctx.delete_project(&project.id).unwrap();
        assert!(ctx.list_projects().unwrap().is_empty());
        assert!(ctx.delete_project(&project.id).is_err());
        // Scripts remain on disk after removing the project record.
        assert!(project.path.join(".devforge").join("activate.ps1").exists());
        let history = ctx.history(None).unwrap();
        assert!(history
            .iter()
            .any(|a| a.kind == "project" && a.title.contains("Removed project")));
    }
}
