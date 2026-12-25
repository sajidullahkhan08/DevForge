//! Central error type used by all services.

/// All errors that can occur in the DevForge backend.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Platform error: {0}")]
    Platform(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Network error: {0}")]
    Network(String),

    #[error("Checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    #[error("Installation failed: {0}")]
    InstallationFailed(String),

    #[error("Verification failed: {0}")]
    VerificationFailed(String),

    #[error("Operation cancelled")]
    Cancelled,

    #[error("{0}")]
    Other(String),
}

/// Convenience result alias.
pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    /// Machine-readable category for frontend error handling.
    pub fn kind(&self) -> &'static str {
        match self {
            AppError::Io(_) => "io",
            AppError::Http(_) | AppError::Network(_) => "network",
            AppError::Database(_) => "database",
            AppError::Json(_) => "json",
            AppError::Platform(_) => "platform",
            AppError::Validation(_) => "validation",
            AppError::NotFound(_) => "notFound",
            AppError::PermissionDenied(_) => "permissionDenied",
            AppError::ChecksumMismatch { .. } => "checksumMismatch",
            AppError::InstallationFailed(_) => "installationFailed",
            AppError::VerificationFailed(_) => "verificationFailed",
            AppError::Cancelled => "cancelled",
            AppError::Other(_) => "other",
        }
    }
}
