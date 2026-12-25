//! Tauri command layer.
//!
//! Every command is a thin wrapper around [`AppContext`]; all business logic
//! lives in the context/services so it can be tested without a webview. Blocking
//! work (database, filesystem, process probing, hashing) is moved onto Tokio's
//! blocking pool.

use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::context::AppContext;
use crate::error::AppError;
use crate::types::{
    Activity, ActivityFilter, AppConfig, AppConfigPatch, DashboardSummary, DetectionResult,
    EnvBackupInfo, EnvMutation, EnvPreview, EnvScope, InstallDispatch, InstallRequest,
    InstallationPlan, InstalledPackageView, PackageCategory, PackageDefinition, ProfileDefinition,
    ProjectActivation, ProjectConfig, ProjectScanResult, QueueItemInfo, QueueSnapshot,
    RefreshResult, ReorderDirection, SearchResponse, SystemHealth, UpdateInfo, VerificationRun,
};

/// Structured error returned to the frontend (`kind` is machine-readable).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub kind: String,
    pub message: String,
}

impl From<AppError> for CommandError {
    fn from(err: AppError) -> Self {
        Self {
            kind: err.kind().to_string(),
            message: err.to_string(),
        }
    }
}

pub type CmdResult<T> = std::result::Result<T, CommandError>;

fn join_error(err: tokio::task::JoinError) -> CommandError {
    CommandError {
        kind: "other".to_string(),
        message: format!("background task failed: {err}"),
    }
}

fn ctx(state: &State<'_, Arc<AppContext>>) -> Arc<AppContext> {
    state.inner().clone()
}

/// Run blocking work on the blocking pool and flatten both error layers.
async fn blocking<T, F>(f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(result) => result.map_err(CommandError::from),
        Err(err) => Err(join_error(err)),
    }
}

// -------------------------------------------------------------------------
// System
// -------------------------------------------------------------------------

#[tauri::command]
pub fn system_health(state: State<'_, Arc<AppContext>>) -> SystemHealth {
    state.health()
}

#[tauri::command]
pub async fn dashboard_summary(state: State<'_, Arc<AppContext>>) -> CmdResult<DashboardSummary> {
    let ctx = ctx(&state);
    blocking(move || ctx.dashboard()).await
}

// -------------------------------------------------------------------------
// Discovery / catalogue / profiles
// -------------------------------------------------------------------------

#[tauri::command]
pub async fn discovery_search(
    state: State<'_, Arc<AppContext>>,
    query: String,
    category: Option<PackageCategory>,
) -> CmdResult<SearchResponse> {
    let ctx = ctx(&state);
    blocking(move || ctx.search(&query, category)).await
}

#[tauri::command]
pub async fn discovery_refresh(state: State<'_, Arc<AppContext>>) -> CmdResult<RefreshResult> {
    let ctx = ctx(&state);
    blocking(move || ctx.refresh_catalogue()).await
}

#[tauri::command]
pub fn discovery_get_package(
    state: State<'_, Arc<AppContext>>,
    id: String,
) -> Option<PackageDefinition> {
    state.package(&id)
}

#[tauri::command]
pub fn profiles_list(state: State<'_, Arc<AppContext>>) -> Vec<ProfileDefinition> {
    state.profiles()
}

#[tauri::command]
pub fn profile_get(state: State<'_, Arc<AppContext>>, id: String) -> CmdResult<ProfileDefinition> {
    state.profile(&id).map_err(CommandError::from)
}

#[tauri::command]
pub async fn profile_plan(
    state: State<'_, Arc<AppContext>>,
    profile_id: String,
    include_optional: Option<bool>,
) -> CmdResult<InstallationPlan> {
    let ctx = ctx(&state);
    let include_optional = include_optional.unwrap_or(false);
    blocking(move || ctx.profile_plan(&profile_id, include_optional)).await
}

// -------------------------------------------------------------------------
// Planning & installation
// -------------------------------------------------------------------------

#[tauri::command]
pub async fn install_plan(
    state: State<'_, Arc<AppContext>>,
    requests: Vec<InstallRequest>,
) -> CmdResult<InstallationPlan> {
    let ctx = ctx(&state);
    blocking(move || ctx.plan(requests)).await
}

#[tauri::command]
pub fn install_execute(
    state: State<'_, Arc<AppContext>>,
    plan: InstallationPlan,
) -> CmdResult<Vec<QueueItemInfo>> {
    state.execute_plan(&plan).map_err(CommandError::from)
}

#[tauri::command]
pub async fn install_package(
    state: State<'_, Arc<AppContext>>,
    package_id: String,
    version: Option<String>,
) -> CmdResult<InstallDispatch> {
    let ctx = ctx(&state);
    blocking(move || ctx.dispatch_install(&package_id, version)).await
}

#[tauri::command]
pub fn install_cancel(state: State<'_, Arc<AppContext>>, item_id: String) -> CmdResult<()> {
    state.queue().cancel(&item_id).map_err(CommandError::from)
}

#[tauri::command]
pub fn install_retry(state: State<'_, Arc<AppContext>>, item_id: String) -> CmdResult<()> {
    state.queue().retry(&item_id).map_err(CommandError::from)
}

#[tauri::command]
pub async fn install_uninstall(
    state: State<'_, Arc<AppContext>>,
    package_id: String,
) -> CmdResult<()> {
    let ctx = ctx(&state);
    ctx.uninstall(&package_id).await.map_err(CommandError::from)
}

#[tauri::command]
pub async fn install_verify(
    state: State<'_, Arc<AppContext>>,
    package_id: String,
) -> CmdResult<VerificationRun> {
    let ctx = ctx(&state);
    blocking(move || ctx.verify(&package_id)).await
}

#[tauri::command]
pub fn verification_history(
    state: State<'_, Arc<AppContext>>,
    package_id: String,
) -> CmdResult<Vec<VerificationRun>> {
    state
        .verification_runs(&package_id)
        .map_err(CommandError::from)
}

// -------------------------------------------------------------------------
// Queue
// -------------------------------------------------------------------------

#[tauri::command]
pub fn queue_snapshot(state: State<'_, Arc<AppContext>>) -> CmdResult<QueueSnapshot> {
    state.queue_snapshot().map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_enqueue(
    state: State<'_, Arc<AppContext>>,
    package_id: String,
    version: Option<String>,
) -> CmdResult<QueueItemInfo> {
    let id = crate::types::PackageId::new(package_id).map_err(CommandError::from)?;
    state
        .queue()
        .enqueue_package(id, version)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_pause(state: State<'_, Arc<AppContext>>) -> CmdResult<()> {
    state.queue().pause().map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_resume(state: State<'_, Arc<AppContext>>) -> CmdResult<()> {
    state.queue().resume().map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_cancel(state: State<'_, Arc<AppContext>>, item_id: String) -> CmdResult<()> {
    state.queue().cancel(&item_id).map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_retry(state: State<'_, Arc<AppContext>>, item_id: String) -> CmdResult<()> {
    state.queue().retry(&item_id).map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_retry_all_failed(state: State<'_, Arc<AppContext>>) -> CmdResult<usize> {
    state.queue().retry_all_failed().map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_remove(state: State<'_, Arc<AppContext>>, item_id: String) -> CmdResult<()> {
    state.queue().remove(&item_id).map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_reorder(
    state: State<'_, Arc<AppContext>>,
    item_id: String,
    direction: ReorderDirection,
) -> CmdResult<()> {
    state
        .queue_reorder(&item_id, direction)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_clear_finished(state: State<'_, Arc<AppContext>>) -> CmdResult<usize> {
    state.queue().clear_finished().map_err(CommandError::from)
}

// -------------------------------------------------------------------------
// Installed packages, updates & detection
// -------------------------------------------------------------------------

#[tauri::command]
pub async fn installed_list(
    state: State<'_, Arc<AppContext>>,
    refresh: Option<bool>,
) -> CmdResult<Vec<InstalledPackageView>> {
    let ctx = ctx(&state);
    let refresh = refresh.unwrap_or(false);
    blocking(move || ctx.installed(refresh)).await
}

#[tauri::command]
pub async fn updates_list(state: State<'_, Arc<AppContext>>) -> CmdResult<Vec<UpdateInfo>> {
    let ctx = ctx(&state);
    blocking(move || ctx.updates()).await
}

#[tauri::command]
pub async fn detection_detect(
    state: State<'_, Arc<AppContext>>,
    package_id: String,
) -> CmdResult<DetectionResult> {
    let ctx = ctx(&state);
    blocking(move || ctx.detect(&package_id)).await
}

#[tauri::command]
pub async fn detection_detect_all(
    state: State<'_, Arc<AppContext>>,
) -> CmdResult<Vec<DetectionResult>> {
    let ctx = ctx(&state);
    blocking(move || Ok(ctx.detect_all())).await
}

// -------------------------------------------------------------------------
// Environment
// -------------------------------------------------------------------------

#[tauri::command]
pub async fn environment_preview(
    state: State<'_, Arc<AppContext>>,
    mutations: Vec<EnvMutation>,
) -> CmdResult<EnvPreview> {
    let ctx = ctx(&state);
    blocking(move || ctx.preview_environment(mutations)).await
}

#[tauri::command]
pub async fn environment_apply(
    state: State<'_, Arc<AppContext>>,
    mutations: Vec<EnvMutation>,
) -> CmdResult<EnvPreview> {
    let ctx = ctx(&state);
    blocking(move || ctx.apply_environment(mutations)).await
}

#[tauri::command]
pub async fn environment_revert(
    state: State<'_, Arc<AppContext>>,
    backup_id: String,
) -> CmdResult<()> {
    let ctx = ctx(&state);
    blocking(move || ctx.revert_environment(&backup_id)).await
}

#[tauri::command]
pub fn environment_list_backups(
    state: State<'_, Arc<AppContext>>,
) -> CmdResult<Vec<EnvBackupInfo>> {
    state.env_backups().map_err(CommandError::from)
}

#[tauri::command]
pub fn environment_get_path(
    state: State<'_, Arc<AppContext>>,
    scope: EnvScope,
) -> CmdResult<Vec<String>> {
    state.env_get_path(scope).map_err(CommandError::from)
}

#[tauri::command]
pub fn environment_get_variable(
    state: State<'_, Arc<AppContext>>,
    scope: EnvScope,
    name: String,
) -> CmdResult<Option<String>> {
    state
        .env_get_variable(scope, &name)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn environment_set_variable(
    state: State<'_, Arc<AppContext>>,
    scope: EnvScope,
    name: String,
    value: String,
) -> CmdResult<EnvPreview> {
    let ctx = ctx(&state);
    blocking(move || ctx.env_set_variable(scope, &name, &value)).await
}

#[tauri::command]
pub async fn environment_remove_variable(
    state: State<'_, Arc<AppContext>>,
    scope: EnvScope,
    name: String,
) -> CmdResult<EnvPreview> {
    let ctx = ctx(&state);
    blocking(move || ctx.env_remove_variable(scope, &name)).await
}

// -------------------------------------------------------------------------
// Settings
// -------------------------------------------------------------------------

#[tauri::command]
pub fn settings_get(state: State<'_, Arc<AppContext>>) -> AppConfig {
    state.settings()
}

#[tauri::command]
pub fn settings_update(
    state: State<'_, Arc<AppContext>>,
    patch: AppConfigPatch,
) -> CmdResult<AppConfig> {
    state.update_settings(patch).map_err(CommandError::from)
}

#[tauri::command]
pub fn settings_reset(state: State<'_, Arc<AppContext>>) -> CmdResult<AppConfig> {
    state.reset_settings().map_err(CommandError::from)
}

// -------------------------------------------------------------------------
// Projects
// -------------------------------------------------------------------------

#[tauri::command]
pub fn projects_list(state: State<'_, Arc<AppContext>>) -> CmdResult<Vec<ProjectConfig>> {
    state.list_projects().map_err(CommandError::from)
}

#[tauri::command]
pub fn project_get(state: State<'_, Arc<AppContext>>, id: String) -> CmdResult<ProjectConfig> {
    state.project(&id).map_err(CommandError::from)
}

#[tauri::command]
pub async fn project_scan(
    state: State<'_, Arc<AppContext>>,
    path: String,
) -> CmdResult<ProjectScanResult> {
    let ctx = ctx(&state);
    blocking(move || ctx.scan_project(std::path::Path::new(&path))).await
}

#[tauri::command]
pub async fn project_create(
    state: State<'_, Arc<AppContext>>,
    name: String,
    path: String,
) -> CmdResult<ProjectConfig> {
    let ctx = ctx(&state);
    blocking(move || ctx.create_project(&name, std::path::Path::new(&path))).await
}

#[tauri::command]
pub fn project_delete(state: State<'_, Arc<AppContext>>, id: String) -> CmdResult<()> {
    state.delete_project(&id).map_err(CommandError::from)
}

#[tauri::command]
pub fn project_pin_version(
    state: State<'_, Arc<AppContext>>,
    id: String,
    package_id: String,
    version: String,
) -> CmdResult<ProjectConfig> {
    state
        .pin_project_version(&id, &package_id, &version)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn project_unpin_version(
    state: State<'_, Arc<AppContext>>,
    id: String,
    package_id: String,
) -> CmdResult<ProjectConfig> {
    state
        .unpin_project_version(&id, &package_id)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn project_plan(
    state: State<'_, Arc<AppContext>>,
    id: String,
) -> CmdResult<InstallationPlan> {
    let ctx = ctx(&state);
    blocking(move || ctx.project_plan(&id)).await
}

#[tauri::command]
pub async fn project_activation_preview(
    state: State<'_, Arc<AppContext>>,
    id: String,
) -> CmdResult<ProjectActivation> {
    let ctx = ctx(&state);
    blocking(move || ctx.project_activation_preview(&id)).await
}

#[tauri::command]
pub async fn project_generate_scripts(
    state: State<'_, Arc<AppContext>>,
    id: String,
) -> CmdResult<ProjectActivation> {
    let ctx = ctx(&state);
    blocking(move || ctx.generate_project_scripts(&id)).await
}

// -------------------------------------------------------------------------
// History
// -------------------------------------------------------------------------

#[tauri::command]
pub fn history_list(
    state: State<'_, Arc<AppContext>>,
    filter: Option<ActivityFilter>,
) -> CmdResult<Vec<Activity>> {
    state.history(filter).map_err(CommandError::from)
}

#[tauri::command]
pub fn history_clear(state: State<'_, Arc<AppContext>>) -> CmdResult<usize> {
    state.clear_history().map_err(CommandError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_error_is_structured() {
        let err = CommandError::from(AppError::NotFound("package 'x' not found".into()));
        assert_eq!(err.kind, "notFound");
        assert_eq!(err.message, "Not found: package 'x' not found");
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["kind"], "notFound");
        assert!(json["message"].as_str().unwrap().contains("package 'x'"));
    }

    #[test]
    fn command_error_kinds_cover_error_variants() {
        let cases: [(AppError, &str); 6] = [
            (AppError::Validation("v".into()), "validation"),
            (AppError::PermissionDenied("p".into()), "permissionDenied"),
            (AppError::Cancelled, "cancelled"),
            (
                AppError::InstallationFailed("i".into()),
                "installationFailed",
            ),
            (
                AppError::VerificationFailed("v".into()),
                "verificationFailed",
            ),
            (
                AppError::ChecksumMismatch {
                    expected: "a".into(),
                    actual: "b".into(),
                },
                "checksumMismatch",
            ),
        ];
        for (err, kind) in cases {
            let cmd: CommandError = err.into();
            assert_eq!(cmd.kind, kind);
            assert!(!cmd.message.is_empty());
        }
    }
}
