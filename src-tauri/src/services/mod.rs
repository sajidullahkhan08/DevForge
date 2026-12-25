//! Business logic services.

pub mod archive;
pub mod detection;
pub mod discovery;
pub mod download;
pub mod environment;
pub mod install;
pub mod planner;
pub mod projects;
pub mod queue;
pub mod registry;
pub mod verification;

pub use archive::{extract_archive, ArchiveFormat, ExtractionSummary};
pub use detection::DetectionService;
pub use discovery::DiscoveryService;
pub use download::{DownloadConfig, DownloadService};
pub use environment::EnvironmentService;
pub use install::{InstallEngine, InstallEngineOptions};
pub use planner::Planner;
pub use projects::ProjectService;
pub use queue::{QueueExecutor, QueueService};
pub use registry::RegistryService;
pub use verification::VerificationService;
