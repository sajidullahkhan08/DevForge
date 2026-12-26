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
- DB path: Use `dirs` crate for app data dir
- Windows: `%APPDATA%\DevForge\devforge.db`
- macOS: `~/Library/Application Support/DevForge/devforge.db`
- Linux: `~/.local/share/devforge/devforge.db`

## Status

- [x] Schema defined
- [x] Migration system
- [x] CRUD operations
- [x] Indexes
- [x] Tests written
- [ ] Backup/restore

### Implementation Notes (2026-12-25)
- Implemented in `src-tauri/src/storage/database.rs`. Schema version 1 is applied via `PRAGMA user_version`.
- `verification_runs` intentionally has no foreign key (`installations.package_id` is not unique) - only an index. `queue_items` adds `plan_id`, `is_dependency`, `error` and `attempts`; `installations` adds `env_status`.
- Backup/restore remains open by design: settings reset and per-change environment backups exist in `ConfigService`/`EnvironmentService` (see ADR-012/ADR-013), but there is no copy/restore of the SQLite file itself in the UI (ADR-014).
- WAL journal mode is used; a manual backup should copy `devforge.db` (plus `-wal`/`-shm` if present) with the app closed.