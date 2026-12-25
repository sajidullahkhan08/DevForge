//! Activity log and dashboard domain types.

use serde::{Deserialize, Serialize};

use super::package::PackageId;

/// An entry in the activity log.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub level: String,
    pub title: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub package_id: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Filter for listing activities.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityFilter {
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub package_id: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Stored installation record.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    pub id: String,
    pub package_id: PackageId,
    pub version: String,
    pub method: String,
    pub source: String,
    #[serde(default)]
    pub install_dir: Option<String>,
    #[serde(default)]
    pub detected_version: Option<String>,
    #[serde(default)]
    pub available_version: Option<String>,
    pub verification_status: String,
    pub env_status: String,
    pub is_active: bool,
    pub installed_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// An installed package enriched with catalogue information for the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPackageView {
    pub installation: Installation,
    pub name: String,
    pub description: String,
    pub category: String,
    #[serde(default)]
    pub latest_version: Option<String>,
    pub update_available: bool,
    #[serde(default)]
    pub detection: Option<super::detection::DetectionResult>,
}

/// System health information shown on the dashboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemHealth {
    pub os: String,
    pub os_version: String,
    pub arch: String,
    pub is_admin: bool,
    pub data_dir: String,
    pub install_dir: String,
    pub db_path: String,
    pub catalogue_packages: usize,
    pub catalogue_profiles: usize,
}

/// Dashboard aggregate.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub installed_count: usize,
    pub verified_count: usize,
    pub updates_available: usize,
    pub queue_pending: usize,
    pub queue_running: usize,
    pub queue_failed: usize,
    pub recent_activities: Vec<Activity>,
    pub recent_installs: Vec<InstalledPackageView>,
    pub updates: Vec<UpdateInfo>,
    pub system: SystemHealth,
}

/// Available update for an installed package.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub package_id: PackageId,
    pub name: String,
    pub installed_version: String,
    pub latest_version: String,
}
