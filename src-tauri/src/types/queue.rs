//! Installation queue domain types.

use serde::{Deserialize, Serialize};

use super::package::PackageId;

/// Persistent state of a queue item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueueItemState {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl QueueItemState {
    pub fn as_str(self) -> &'static str {
        match self {
            QueueItemState::Pending => "pending",
            QueueItemState::Running => "running",
            QueueItemState::Completed => "completed",
            QueueItemState::Failed => "failed",
            QueueItemState::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "running" => QueueItemState::Running,
            "completed" => QueueItemState::Completed,
            "failed" => QueueItemState::Failed,
            "cancelled" => QueueItemState::Cancelled,
            _ => QueueItemState::Pending,
        }
    }
}

/// A row in `queue_items`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItemInfo {
    pub id: String,
    pub package_id: PackageId,
    #[serde(default)]
    pub version: Option<String>,
    pub state: QueueItemState,
    pub position: i64,
    #[serde(default)]
    pub plan_id: Option<String>,
    #[serde(default)]
    pub is_dependency: bool,
    #[serde(default)]
    pub error: Option<String>,
    pub attempts: i64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// Snapshot of the queue state for the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub items: Vec<QueueItemInfo>,
    pub paused: bool,
    pub running_item_id: Option<String>,
}

/// Direction for queue reordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReorderDirection {
    Up,
    Down,
}

/// Event emitted by the installation queue (progress for a running item, or a
/// full snapshot whenever queue state changes).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum QueueEvent {
    Progress {
        #[serde(flatten)]
        event: super::install::InstallProgressEvent,
    },
    Snapshot {
        snapshot: QueueSnapshot,
    },
}
