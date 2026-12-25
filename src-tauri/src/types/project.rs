//! Project pinning domain types.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Target script platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScriptPlatform {
    Windows,
    Unix,
}

impl ScriptPlatform {
    pub const fn label(self) -> &'static str {
        match self {
            ScriptPlatform::Windows => "PowerShell",
            ScriptPlatform::Unix => "Bash",
        }
    }
}

/// A project with pinned tool versions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfig {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    /// package id -> pinned version
    #[serde(default)]
    pub pinned_versions: BTreeMap<String, String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// Generated activation script.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationScript {
    pub platform: ScriptPlatform,
    pub content: String,
    pub path: PathBuf,
}

/// The pair of activation scripts for a project plus generation warnings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectActivation {
    pub project_id: String,
    pub scripts: Vec<ActivationScript>,
    pub warnings: Vec<String>,
    pub generated_at: chrono::DateTime<chrono::Utc>,
}

/// A tool version suggestion produced by scanning a project folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSuggestion {
    pub package_id: String,
    pub package_name: String,
    /// Version requested by the project files (empty when inferred from presence only).
    pub requested_version: String,
    /// Matching catalogue version, when one exists.
    pub resolved_version: Option<String>,
    /// Default/current catalogue version (used as a fallback pin when nothing matches).
    pub latest_version: Option<String>,
    /// File (and line) that produced this suggestion.
    pub source: String,
    pub reason: String,
}

/// Result of scanning a project directory for known toolchain files.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectScanResult {
    pub path: PathBuf,
    pub name: String,
    pub suggestions: Vec<ProjectSuggestion>,
    pub detected_files: Vec<String>,
    pub notes: Vec<String>,
}
