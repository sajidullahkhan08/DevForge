# Module Spec: Environment

## Overview

The Environment module manages PATH and environment variables with backup/restore, preview, and validation capabilities.

## Requirements

### FR-ENV-001: PATH Management
- Add entries to PATH (user/system scope)
- Remove entries from PATH
- Deduplicate PATH entries
- Preserve unrelated entries
- Backup before changes
- Individual reversal support

### FR-ENV-002: Variable Management
- Set environment variables (user/system scope)
- Remove environment variables
- Preview changes before applying
- Validate names and values
- Dry-run mode

### FR-ENV-003: Environment Templates
- Provide templates for common setups
- Apply templates in one operation
- Backup before applying
- Support customization

## Design

### Types

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnvScope {
    User,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathStrategy {
    Append,
    Prepend,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvPreview {
    pub changes: Vec<EnvChange>,
    pub outcome: PreviewOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvChange {
    pub change_type: ChangeType,
    pub scope: EnvScope,
    pub name: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeType {
    Added,
    Modified,
    Removed,
    Unchanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreviewOutcome {
    Applied,
    AlreadySatisfied,
    NoChanges,
}
```

### Service

```rust
pub struct EnvironmentService {
    ctx: Arc<AppContext>,
    backup_store: BackupStore,
}

impl EnvironmentService {
    pub async fn preview(&self, mutations: Vec<EnvMutation>) -> Result<EnvPreview>;
    pub async fn apply(&self, mutations: Vec<EnvMutation>) -> Result<EnvPreview>;
    pub async fn revert(&self, backup_id: &str) -> Result<()>;
    pub async fn get_path(&self, scope: EnvScope) -> Result<Vec<String>>;
    pub async fn set_path(&self, scope: EnvScope, entries: &[String]) -> Result<()>;
    pub async fn get_variable(&self, scope: EnvScope, name: &str) -> Result<Option<String>>;
    pub async fn set_variable(&self, scope: EnvScope, name: &str, value: &str) -> Result<()>;
    pub async fn remove_variable(&self, scope: EnvScope, name: &str) -> Result<()>;
}
```

### Platform Abstraction

```rust
trait Platform {
    fn get_env_var(&self, name: &str, scope: EnvScope) -> Result<Option<String>>;
    fn set_env_var(&self, name: &str, value: &str, scope: EnvScope) -> Result<()>;
    fn remove_env_var(&self, name: &str, scope: EnvScope) -> Result<()>;
    fn get_path(&self, scope: EnvScope) -> Result<Vec<String>>;
    fn set_path(&self, entries: &[String], scope: EnvScope) -> Result<()>;
}

// Windows implementation using Win32 API
#[cfg(windows)]
struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn get_env_var(&self, name: &str, scope: EnvScope) -> Result<Option<String>> {
        // Use GetEnvironmentVariable or Registry
        // User: HKCU\Environment
        // System: HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment
    }
    
    fn set_path(&self, entries: &[String], scope: EnvScope) -> Result<()> {
        // Write to registry
        // Broadcast WM_SETTINGCHANGE
    }
}
```

### Backup/Restore

```rust
pub struct BackupStore {
    db: Arc<Database>,
}

impl BackupStore {
    pub async fn create_backup(&self, scope: EnvScope, snapshot: EnvSnapshot) -> Result<String>;
    pub async fn restore_backup(&self, backup_id: &str) -> Result<()>;
    pub async fn list_backups(&self) -> Result<Vec<BackupInfo>>;
}
```

## Implementation Notes

### Original Reference
- `../electron/main/services/environment/EnvironmentManager.ts` - Full manager
- `../shared/path-utils.ts` - PATH utilities

### Key Improvements
1. Direct Win32 API (no PowerShell Test-Path)
2. Type-safe mutation enum (not string actions)
3. Atomic backup/restore
4. No shell escaping

### Windows-Specific Notes
- User env vars: `HKCU\Environment`
- System env vars: `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment`
- PATH changes require `WM_SETTINGCHANGE` broadcast
- System scope requires admin privileges

### macOS-Specific Notes
- User env: `~/.zshrc` or `~/.bash_profile`
- System env: `/etc/paths.d/` or `/etc/environment`
- LaunchAgent for GUI apps

### Linux-Specific Notes
- User env: `~/.bashrc`, `~/.zshrc`, `~/.profile`
- System env: `/etc/environment`, `/etc/profile.d/`
- XDG spec compliance

## Status

- [x] Types defined
- [x] Platform trait
- [x] Windows implementation
- [x] macOS implementation (best-effort managed store)
- [x] Linux implementation (best-effort managed store)
- [x] Backup/restore
- [x] Preview mode
- [x] Tauri commands
- [~] Frontend integration (detection preview on Environment; no dedicated page)
- [x] Tests written

### Implementation Notes (2026-12-25)
- Implemented in `src-tauri/src/services/environment.rs` + `platform/`. Windows writes the real user/system environment via Win32 Registry and broadcasts `WM_SETTINGCHANGE`. macOS/Linux persist changes in a managed `unix_env.json` merged over the process environment (activating them in login shells needs a shell restart; not system-wide).
- Backups are JSON files under `<data_dir>/env_backups/` (one per apply that changes something). Failed applies roll back already-applied writes and delete the backup. `PreviewOutcome::Applied` on a preview means "would apply changes"; empty changes with mutations returns `AlreadySatisfied`, no mutations returns `NoChanges`.
- Phase 6: `environment_preview/apply/revert/list_backups/get_path/get_variable/set_variable/remove_variable` commands. The Environment page provides User/System tabs, PATH list/add/remove/dedupe, variable lookup/set/remove, a before/after preview dialog before every apply, and backup revert with confirmation.