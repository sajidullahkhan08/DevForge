//! Verification domain types.

use serde::{Deserialize, Serialize};

use super::package::PackageId;

/// Overall verification outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VerificationOutcome {
    Verified,
    Partial,
    Failed,
    Unknown,
}

impl VerificationOutcome {
    pub const fn label(self) -> &'static str {
        match self {
            VerificationOutcome::Verified => "Verified",
            VerificationOutcome::Partial => "Partial",
            VerificationOutcome::Failed => "Failed",
            VerificationOutcome::Unknown => "Unknown",
        }
    }
}

/// Kind of verification check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckType {
    Command,
    File,
    Registry,
    Service,
    WinGet,
}

/// Result of a single verification check.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationCheck {
    pub check_type: CheckType,
    pub name: String,
    pub passed: bool,
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    pub duration_ms: u64,
}

/// A complete verification run.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationRun {
    pub id: String,
    pub package_id: PackageId,
    pub run_at: chrono::DateTime<chrono::Utc>,
    pub outcome: VerificationOutcome,
    pub checks: Vec<VerificationCheck>,
}
