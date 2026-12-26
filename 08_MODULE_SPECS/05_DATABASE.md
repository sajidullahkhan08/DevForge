# Module Spec: Database

## Overview

SQLite database for persistent state (installations, verification runs, activities, queue).

## Requirements

- ACID transactions
- Relational queries
- Migration support
- Backup/restore
- Cross-platform (bundled SQLite)

## Design

### Schema

```sql
CREATE TABLE installations (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    version TEXT NOT NULL,
    method TEXT NOT NULL,
    source TEXT NOT NULL,
    install_dir TEXT,
    detected_version TEXT,
    available_version TEXT,
    verification_status TEXT NOT NULL,
    env_status TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1,
    installed_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE verification_runs (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    run_at TEXT NOT NULL,
    outcome TEXT NOT NULL,
    checks TEXT NOT NULL,
    FOREIGN KEY (package_id) REFERENCES installations(package_id)
);

CREATE TABLE activities (
    id TEXT PRIMARY KEY,
    type TEXT NOT NULL,
    level TEXT NOT NULL,
    title TEXT NOT NULL,
    message TEXT,
    package_id TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE queue_items (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    version TEXT,
    state TEXT NOT NULL,
    position INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_installations_package_id ON installations(package_id);
CREATE INDEX idx_activities_created_at ON activities(created_at);
CREATE INDEX idx_queue_items_position ON queue_items(position);
```

### Service

```rust
pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn new(path: &Path) -> Result<Self>;
    pub fn migrate(&self) -> Result<()>;
    pub fn list_installations(&self) -> Result<Vec<Installation>>;
    pub fn get_installation(&self, id: &str) -> Result<Option<Installation>>;
    pub fn add_installation(&self, inst: &Installation) -> Result<()>;
    pub fn update_installation(&self, inst: &Installation) -> Result<()>;
    pub fn delete_installation(&self, id: &str) -> Result<()>;
    pub fn add_activity(&self, activity: &Activity) -> Result<()>;
    pub fn list_activities(&self, filter: ActivityFilter) -> Result<Vec<Activity>>;
    pub fn add_verification_run(&self, run: &VerificationRun) -> Result<()>;
    pub fn list_verification_runs(&self, package_id: &str) -> Result<Vec<VerificationRun>>;
}
```

### Migration System

```rust
pub fn migrate(conn: &Connection) -> Result<()> {
    let version = get_schema_version(conn)?;
    
    if version < 1 {
        // Initial schema
        conn.execute_batch(INITIAL_SCHEMA)?;
        set_schema_version(conn, 1)?;
    }
    
    if version < 2 {
        // Add new columns
        // ...
        set_schema_version(conn, 2)?;
    }
    
    Ok(())
}
```

## Implementation Notes

### Original Reference
- `../electron/main/services/database/Database.ts` - Original DB

### Key Improvements
1. Fewer tables (4 vs 10+)
2. Simpler migrations
3. Bundled SQLite (no system dependency)
4. Clear schema with indexes

### Cross-Platform Considerations
- DB path: Use `dirs` crate for the app data dir, under `DevForgeRust` (not `DevForge`/`devforge`, which collides with the legacy Electron app on Windows).
- Windows: `%APPDATA%\DevForgeRust\devforge.db`
- macOS: `~/Library/Application Support/DevForgeRust/devforge.db`
- Linux: `~/.local/share/DevForgeRust/devforge.db`

## Status

- [x] Schema defined
- [x] Migration system
- [x] CRUD operations
- [x] Indexes
- [x] Tests written
- [x] Foreign-schema detection, backup and fresh recreate
- [ ] In-app Backup/restore

### Implementation Notes (2026-12-25)
- Implemented in `src-tauri/src/storage/database.rs`. Schema version 1 is applied via `PRAGMA user_version`.
- `verification_runs` intentionally has no foreign key (`installations.package_id` is not unique) - only an index. `queue_items` adds `plan_id`, `is_dependency`, `error` and `attempts`; `installations` adds `env_status`.
- Backup/restore remains open by design: settings reset and per-change environment backups exist in `ConfigService`/`EnvironmentService` (see ADR-012/ADR-013), but there is no copy/restore of the SQLite file itself in the UI (ADR-014).
- WAL journal mode is used; a manual backup should copy `devforge.db` (plus `-wal`/`-shm` if present) with the app closed.

### Implementation Notes (2026-12-26) - Legacy Data Isolation & Foreign Schema Recovery
- Root cause of the Dashboard/Installed `Database error: Invalid column type Integer at index: 0, name: id`: the legacy Electron DevForge stores its own database at `%APPDATA%\devforge\devforge.db` (17 `installations` rows, `id INTEGER PRIMARY KEY AUTOINCREMENT`, also `PRAGMA user_version = 1`). The Rust edition previously used `<user data dir>/DevForge`, the same directory on case-insensitive Windows, so `Database::migrate` saw version 1, skipped schema creation, and `map_installation` read the INTEGER `id` as a TEXT `String`.
- `default_data_dir()` now uses `<user data dir>/DevForgeRust` (`src-tauri/src/types/settings.rs`), keeping config, DB, projects, downloads and the Unix env store separate from the Electron app's folder.
- `Database::new` in `src-tauri/src/storage/database.rs` validates the schema before trusting `user_version`: `EXPECTED_SCHEMA` lists the exact column names/types for `installations`, `verification_runs`, `activities` and `queue_items`. An empty database is migrated normally; a foreign/incompatible database (missing tables or different column types) is renamed to `devforge.db.bak` (next free `.bak.N`), with `-wal`/`-shm` sidecars moved to matching `.bak*` names, and a fresh schema is created. Databases created by this app are stamped with `PRAGMA application_id = 0x44465632` ("DFV2"); compatible databases without the stamp are still adopted when their tables match, then stamped.
- Regression tests cover the legacy foreign schema being backed up and recreated, and compatible unstamped databases being adopted. Tests only operate on temporary directories, never the real Electron data directory.