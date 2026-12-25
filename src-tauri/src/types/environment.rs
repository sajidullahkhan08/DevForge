//! Environment management domain types.

use serde::{Deserialize, Serialize};

use super::package::EnvScope;

/// Where new PATH entries are placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PathStrategy {
    Append,
    Prepend,
}

/// Requested environment mutation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EnvMutation {
    SetVariable {
        scope: EnvScope,
        name: String,
        value: String,
    },
    RemoveVariable {
        scope: EnvScope,
        name: String,
    },
    AddPath {
        scope: EnvScope,
        entries: Vec<String>,
        #[serde(default)]
        strategy: Option<PathStrategy>,
    },
    RemovePath {
        scope: EnvScope,
        entries: Vec<String>,
    },
    DedupePath {
        scope: EnvScope,
    },
}

/// Type of change in an environment preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeType {
    Added,
    Modified,
    Removed,
    Unchanged,
}

/// A single change in an environment preview.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvChange {
    pub change_type: ChangeType,
    pub scope: EnvScope,
    pub name: String,
    #[serde(default)]
    pub old_value: Option<String>,
    #[serde(default)]
    pub new_value: Option<String>,
}

/// Overall outcome of an environment preview/apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreviewOutcome {
    Applied,
    AlreadySatisfied,
    NoChanges,
}

/// Preview of environment mutations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvPreview {
    pub changes: Vec<EnvChange>,
    pub outcome: PreviewOutcome,
}

/// Metadata about a stored environment backup.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvBackupInfo {
    pub id: String,
    pub scope: EnvScope,
    pub created_at: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub description: Option<String>,
}
