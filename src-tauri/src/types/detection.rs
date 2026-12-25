//! Detection domain types.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::package::PackageId;

/// Where detection evidence came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DetectionSource {
    Database,
    Registry,
    WinGet,
    CommandOutput,
    FilePresence,
    Service,
    NotInstalled,
}

/// Confidence in a detection result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Confidence {
    None,
    Low,
    Medium,
    High,
    Certain,
}

/// Result of detecting a package on the system.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectionResult {
    pub package_id: PackageId,
    pub installed: bool,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub install_dir: Option<PathBuf>,
    pub source: DetectionSource,
    #[serde(default)]
    pub evidence: Vec<String>,
    pub confidence: Confidence,
    pub detected_at: chrono::DateTime<chrono::Utc>,
}

impl DetectionResult {
    pub fn not_installed(package_id: PackageId) -> Self {
        Self {
            package_id,
            installed: false,
            version: None,
            install_dir: None,
            source: DetectionSource::NotInstalled,
            evidence: Vec::new(),
            confidence: Confidence::Certain,
            detected_at: chrono::Utc::now(),
        }
    }
}
