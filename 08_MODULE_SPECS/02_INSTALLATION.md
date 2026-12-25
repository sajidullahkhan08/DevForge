# Module Spec: Installation

## Overview

The Installation module handles planning, executing, and managing software installations with dependency resolution, queue management, and verification.

## Requirements

### FR-INS-001: Installation Planning
- Generate plans before executing
- Resolve dependencies (required/optional)
- Detect circular dependencies
- Topologically order steps
- Estimate disk space
- Detect already-installed packages

### FR-INS-002: Installation Execution
- Serialized queue execution
- Cancellation support
- Retry on failure
- Reordering support
- Real progress reporting
- Graceful error handling

### FR-INS-003: Installation Methods
- WinGet installation
- Verified archive extraction
- Official installer execution
- Project recipe installation
- Auto-select best method

### FR-INS-004: Post-Installation Configuration
- Configure environment variables
- Update PATH
- Run post-install scripts
- Verify installation
- Mark installed only after verification

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRequest {
    pub package_id: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub order: usize,
    pub package_id: String,
    pub name: String,
    pub version: Option<String>,
    pub action: PlanAction,
    pub method: InstallationMethod,
    pub is_dependency: bool,
    pub dependency_kind: Option<DependencyKind>,
    pub reason: Option<String>,
    pub requires_admin: bool,
    pub requires_restart: bool,
    pub estimated_size_bytes: Option<u64>,
    pub environment_changes: Vec<String>,
    pub verification_checks: Vec<String>,
    pub warnings: Vec<String>,
    pub already_installed_version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanAction {
    Install,
    Update,
    Reinstall,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DependencyKind {
    Required,
    Optional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallationMethod {
    WinGet,
    Archive,
    OfficialInstaller,
    ProjectRecipe,
    Auto,
}
```

### Service

```rust
pub struct InstallService {
    ctx: Arc<AppContext>,
}

impl InstallService {
    pub async fn plan(&self, requests: Vec<InstallRequest>) -> Result<InstallationPlan>;
    pub async fn execute(&self, plan_id: &str) -> Result<InstallResult>;
    pub async fn cancel(&self, item_id: &str) -> Result<()>;
    pub async fn retry(&self, item_id: &str) -> Result<()>;
}

pub struct InstallQueue {
    ctx: Arc<AppContext>,
    tx: mpsc::Sender<QueueTask>,
    rx: mpsc::Receiver<QueueTask>,
}

impl InstallQueue {
    pub async fn run(&mut self);
    pub async fn enqueue(&self, task: QueueTask) -> Result<()>;
    pub async fn reorder(&self, item_id: &str, direction: ReorderDirection) -> Result<()>;
}
```

### Dependency Resolution

```rust
pub fn resolve_dependencies(
    packages: &[PackageDefinition],
    registry: &Registry,
) -> Result<Vec<PackageDefinition>, CycleError> {
    // Topological sort with cycle detection
    // Kahn's algorithm or DFS-based
}

pub fn detect_cycles(deps: &DependencyGraph) -> Option<Vec<String>> {
    // DFS-based cycle detection
    // Return cycle path if found
}
```

## Implementation Notes

### Original Reference
- `../electron/main/services/install/InstallationEngine.ts` - Full engine
- `../electron/main/services/install/InstallationQueue.ts` - Queue
- `../shared/types.ts` - Plan types

### Key Improvements
1. Simpler state machine (6 states vs 8)
2. Single progress channel (not per-stage hooks)
3. Direct Win32 API (no PowerShell)
4. Trait-based platform abstraction

### Installation States

```rust
pub enum InstallState {
    Queued,
    Preparing,
    Downloading { progress: f32 },
    Installing,
    Configuring,
    Verifying(VerificationResult),
    Completed(InstallResult),
    Failed(ErrorInfo),
}
```

## Status

- [x] Types defined
- [x] Planning implemented
- [x] Dependency resolution
- [x] Queue implemented
- [x] Download integration
- [x] Verification integration
- [x] Archive extraction (zip, tar.gz, safety checks)
- [x] WinGet install/uninstall via CLI
- [x] Official installer execution
- [x] Uninstall (archive + WinGet)
- [x] Tauri commands
- [x] Frontend integration
- [x] Tests written

### Implementation Notes (2026-12-25)
- Phase 6: engine options are dynamic (`RwLock<InstallEngineOptions>` + `set_options`) and synced from saved settings; updates install the new version, record it via `record_installation_replacing` while deactivating the old row, then delete the previous managed directory and swap PATH entries (new env entries are reverted on failure). `install_plan`/`install_execute`/`install_package`/`install_uninstall`/`install_verify` (`install_cancel`/`install_retry` delegate to the queue) are exposed to the UI; queue events are forwarded as `queue:event` and rendered live on the Queue page with pause/resume/cancel/retry/reorder controls.
- `InstallEngine` (`services/install.rs`) runs preparing → download → extract/install → configure environment → verify → record. Downloads go to `<download_dir>/<pkg>-<version>-<filename>` and are reused when size + SHA-256 still match. Archive installs land in `<install_root>/<package_id>/<version>` with a single top-level archive folder stripped.
- Verification failure removes the freshly extracted directory, records the failed verification run, and returns `VerificationFailed` without recording an installation. `auto_verify = false` records `verificationStatus = "unknown"` without running checks.
- WinGet installs run `winget install --exact --id <id> --silent --accept-package-agreements --accept-source-agreements --disable-interactivity` (plus `installerArgs`); packages with `requiresAdmin` refuse to run when the process is not elevated. Official installers download and run with `installerArgs` (default `/S`; `.msi` via `msiexec /i ... /qn /norestart`); exit code 3010 is treated as success + restart.
- `QueueService` (`services/queue.rs`) delegates each item to a `QueueExecutor` (the engine implements it). A single worker processes pending items in `position` order; broadcasts `QueueEvent::Progress` (flattened `InstallProgressEvent` + `kind: "progress"`) and `QueueEvent::Snapshot`. Running items are cancelled cooperatively through an `Arc<AtomicBool>` (download chunks and stage boundaries); long WinGet/installer subprocesses finish before cancellation takes effect. Queue items interrupted by shutdown are reset to pending on worker start.
- Uninstall refuses to delete directories outside the configured install root; empty `<install_root>/<package_id>` folders are removed; environment PATH entries and variables declared by the package are removed.

## Original Design Notes