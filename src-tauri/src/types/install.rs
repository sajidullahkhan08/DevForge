//! Installation planning and execution domain types.

use serde::{Deserialize, Serialize};

use super::package::{DependencyKind, InstallationMethod, PackageDefinition, PackageId};

/// Request to install a package (optionally pinned to a version).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRequest {
    pub package_id: PackageId,
    #[serde(default)]
    pub version: Option<String>,
}

/// A single step in an installation plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanStep {
    pub order: usize,
    pub package_id: PackageId,
    pub name: String,
    pub version: Option<String>,
    pub action: PlanAction,
    pub method: InstallationMethod,
    pub is_dependency: bool,
    #[serde(default)]
    pub dependency_kind: Option<DependencyKind>,
    #[serde(default)]
    pub reason: Option<String>,
    pub requires_admin: bool,
    pub requires_restart: bool,
    #[serde(default)]
    pub estimated_size_bytes: Option<u64>,
    #[serde(default)]
    pub environment_changes: Vec<String>,
    #[serde(default)]
    pub verification_checks: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub already_installed_version: Option<String>,
}

/// Action performed for a plan step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanAction {
    Install,
    Update,
    Reinstall,
    Skip,
}

impl PlanAction {
    pub const fn label(self) -> &'static str {
        match self {
            PlanAction::Install => "Install",
            PlanAction::Update => "Update",
            PlanAction::Reinstall => "Reinstall",
            PlanAction::Skip => "Skip",
        }
    }
}

/// An installation plan generated before any changes are made.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallationPlan {
    pub id: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub requests: Vec<InstallRequest>,
    pub steps: Vec<PlanStep>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub disk_free_bytes: Option<u64>,
    pub total_estimated_size_bytes: u64,
    pub requires_admin: bool,
    pub requires_restart: bool,
}

/// Result of executing a single installation step.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub package_id: PackageId,
    pub version: String,
    pub method: InstallationMethod,
    pub install_dir: String,
    pub success: bool,
    #[serde(default)]
    pub verification: Option<super::verification::VerificationOutcome>,
    #[serde(default)]
    pub message: Option<String>,
    pub duration_ms: u64,
}

/// High-level installation lifecycle state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum InstallState {
    Queued,
    Preparing,
    Downloading { progress: f32 },
    Installing,
    Configuring,
    Verifying,
    Completed,
    Failed,
    Cancelled,
}

/// Progress event emitted while a queue item is processed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgressEvent {
    pub item_id: String,
    pub package_id: String,
    pub version: Option<String>,
    pub state: InstallState,
    #[serde(default)]
    pub progress: Option<f32>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub downloaded_bytes: Option<u64>,
    #[serde(default)]
    pub total_bytes: Option<u64>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// Result of dispatching an install request: the generated plan and the queue
/// items that were created for it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallDispatch {
    pub plan: InstallationPlan,
    pub items: Vec<super::queue::QueueItemInfo>,
}

/// A dependency graph edge used for planning.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyGraph {
    pub nodes: Vec<PackageDefinition>,
    pub edges: Vec<(String, String)>,
}
