//! SQLite storage for relational data: installations, verification runs,
//! activities and the installation queue.

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::{AppError, Result};
use crate::types::{
    Activity, ActivityFilter, Installation, PackageId, QueueItemInfo, QueueItemState,
    VerificationCheck, VerificationOutcome, VerificationRun,
};

const SCHEMA_VERSION: i64 = 1;
/// SQLite `application_id` stamped on databases created by this backend
/// ("DFV2" in ASCII). Used to detect foreign/legacy database files.
const APPLICATION_ID: i32 = 0x4446_5632;

/// Column layout expected for each table in schema version 1. Used to reject
/// (and safely back up) databases created by other applications, such as the
/// legacy Electron DevForge which also used `%APPDATA%\devforge\devforge.db`.
const EXPECTED_SCHEMA: &[(&str, &[(&str, &str)])] = &[
    (
        "installations",
        &[
            ("id", "TEXT"),
            ("package_id", "TEXT"),
            ("version", "TEXT"),
            ("method", "TEXT"),
            ("source", "TEXT"),
            ("install_dir", "TEXT"),
            ("detected_version", "TEXT"),
            ("available_version", "TEXT"),
            ("verification_status", "TEXT"),
            ("env_status", "TEXT"),
            ("is_active", "INTEGER"),
            ("installed_at", "TEXT"),
            ("updated_at", "TEXT"),
        ],
    ),
    (
        "verification_runs",
        &[
            ("id", "TEXT"),
            ("package_id", "TEXT"),
            ("run_at", "TEXT"),
            ("outcome", "TEXT"),
            ("checks", "TEXT"),
        ],
    ),
    (
        "activities",
        &[
            ("id", "TEXT"),
            ("type", "TEXT"),
            ("level", "TEXT"),
            ("title", "TEXT"),
            ("message", "TEXT"),
            ("package_id", "TEXT"),
            ("created_at", "TEXT"),
        ],
    ),
    (
        "queue_items",
        &[
            ("id", "TEXT"),
            ("package_id", "TEXT"),
            ("version", "TEXT"),
            ("state", "TEXT"),
            ("position", "INTEGER"),
            ("plan_id", "TEXT"),
            ("is_dependency", "INTEGER"),
            ("error", "TEXT"),
            ("attempts", "INTEGER"),
            ("created_at", "TEXT"),
            ("updated_at", "TEXT"),
        ],
    ),
];

const INITIAL_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS installations (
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

CREATE TABLE IF NOT EXISTS verification_runs (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    run_at TEXT NOT NULL,
    outcome TEXT NOT NULL,
    checks TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS activities (
    id TEXT PRIMARY KEY,
    type TEXT NOT NULL,
    level TEXT NOT NULL,
    title TEXT NOT NULL,
    message TEXT,
    package_id TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS queue_items (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    version TEXT,
    state TEXT NOT NULL,
    position INTEGER NOT NULL,
    plan_id TEXT,
    is_dependency INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_installations_package_id ON installations(package_id);
CREATE INDEX IF NOT EXISTS idx_verification_runs_package_id ON verification_runs(package_id);
CREATE INDEX IF NOT EXISTS idx_activities_created_at ON activities(created_at);
CREATE INDEX IF NOT EXISTS idx_queue_items_position ON queue_items(position);
"#;

/// SQLite database wrapper. All methods are synchronous and cheap; the inner
/// connection is protected by a mutex.
pub struct Database {
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl Database {
    /// Open (or create) the database file and run migrations.
    ///
    /// A database file with a foreign or incompatible schema (for example the
    /// legacy Electron DevForge database) is moved aside to `<name>.bak`
    /// instead of failing every query, and a fresh schema is created.
    pub fn new(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let mut conn = match Self::open_prepared(path) {
            Ok(conn) => conn,
            Err(_) => {
                backup_database_files(path)?;
                Self::open_prepared(path)?
            }
        };

        if !schema_is_compatible(&conn)? {
            drop(conn);
            backup_database_files(path)?;
            conn = Self::open_prepared(path)?;
        }

        migrate_connection(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: path.to_path_buf(),
        })
    }

    fn open_prepared(path: &Path) -> Result<Connection> {
        let conn = Connection::open(path)?;
        configure_connection(&conn)?;
        Ok(conn)
    }

    /// Open an in-memory database (used by tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        configure_connection(&conn)?;
        migrate_connection(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: PathBuf::from(":memory:"),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Other("database lock poisoned".into()))
    }

    /// Apply pending migrations based on `PRAGMA user_version`.
    pub fn migrate(&self) -> Result<()> {
        let conn = self.lock()?;
        migrate_connection(&conn)
    }

    pub fn schema_version(&self) -> Result<i64> {
        let conn = self.lock()?;
        Ok(conn.query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    // ---------------------------------------------------------------------
    // Installations
    // ---------------------------------------------------------------------

    fn map_installation(row: &Row<'_>) -> rusqlite::Result<Installation> {
        let package_id: String = row.get(1)?;
        let installed_at: String = row.get(11)?;
        let updated_at: String = row.get(12)?;
        Ok(Installation {
            id: row.get(0)?,
            package_id: PackageId::new(package_id).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
            version: row.get(2)?,
            method: row.get(3)?,
            source: row.get(4)?,
            install_dir: row.get(5)?,
            detected_version: row.get(6)?,
            available_version: row.get(7)?,
            verification_status: row.get(8)?,
            env_status: row.get(9)?,
            is_active: row.get::<_, i64>(10)? != 0,
            installed_at: parse_dt(&installed_at),
            updated_at: parse_dt(&updated_at),
        })
    }

    pub fn list_installations(&self, active_only: bool) -> Result<Vec<Installation>> {
        let conn = self.lock()?;
        let sql = if active_only {
            "SELECT id, package_id, version, method, source, install_dir, detected_version, available_version, verification_status, env_status, is_active, installed_at, updated_at FROM installations WHERE is_active = 1 ORDER BY installed_at DESC"
        } else {
            "SELECT id, package_id, version, method, source, install_dir, detected_version, available_version, verification_status, env_status, is_active, installed_at, updated_at FROM installations ORDER BY installed_at DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], Self::map_installation)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn get_installation(&self, id: &str) -> Result<Option<Installation>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, package_id, version, method, source, install_dir, detected_version, available_version, verification_status, env_status, is_active, installed_at, updated_at FROM installations WHERE id = ?1",
                params![id],
                Self::map_installation,
            )
            .optional()?;
        Ok(row)
    }

    pub fn get_active_installation(&self, package_id: &str) -> Result<Option<Installation>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, package_id, version, method, source, install_dir, detected_version, available_version, verification_status, env_status, is_active, installed_at, updated_at FROM installations WHERE package_id = ?1 AND is_active = 1 ORDER BY installed_at DESC LIMIT 1",
                params![package_id],
                Self::map_installation,
            )
            .optional()?;
        Ok(row)
    }

    pub fn add_installation(&self, inst: &Installation) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO installations (id, package_id, version, method, source, install_dir, detected_version, available_version, verification_status, env_status, is_active, installed_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                inst.id,
                inst.package_id.as_str(),
                inst.version,
                inst.method,
                inst.source,
                inst.install_dir,
                inst.detected_version,
                inst.available_version,
                inst.verification_status,
                inst.env_status,
                inst.is_active as i64,
                inst.installed_at.to_rfc3339(),
                inst.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn update_installation(&self, inst: &Installation) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE installations SET version = ?2, method = ?3, source = ?4, install_dir = ?5, detected_version = ?6, available_version = ?7, verification_status = ?8, env_status = ?9, is_active = ?10, updated_at = ?11 WHERE id = ?1",
            params![
                inst.id,
                inst.version,
                inst.method,
                inst.source,
                inst.install_dir,
                inst.detected_version,
                inst.available_version,
                inst.verification_status,
                inst.env_status,
                inst.is_active as i64,
                inst.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Mark all active installations of a package as inactive.
    pub fn deactivate_package(&self, package_id: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE installations SET is_active = 0, updated_at = ?2 WHERE package_id = ?1 AND is_active = 1",
            params![package_id, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn delete_installation(&self, id: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM installations WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Record a successful installation, deactivating all previous active
    /// rows for the same package in a single transaction.
    pub fn record_installation(&self, inst: &Installation) -> Result<()> {
        self.record_installation_replacing(inst, &[])
    }

    /// Like [`record_installation`](Self::record_installation), but removes
    /// `remove_paths` from disk only after the new row is committed. This lets
    /// an update replace the previous version directory atomically from the
    /// database's point of view.
    pub fn record_installation_replacing(
        &self,
        inst: &Installation,
        remove_paths: &[PathBuf],
    ) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE installations SET is_active = 0, updated_at = ?2 WHERE package_id = ?1 AND is_active = 1",
            params![inst.package_id.as_str(), Utc::now().to_rfc3339()],
        )?;
        tx.execute(
            "INSERT INTO installations (id, package_id, version, method, source, install_dir, detected_version, available_version, verification_status, env_status, is_active, installed_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                inst.id,
                inst.package_id.as_str(),
                inst.version,
                inst.method,
                inst.source,
                inst.install_dir,
                inst.detected_version,
                inst.available_version,
                inst.verification_status,
                inst.env_status,
                inst.is_active as i64,
                inst.installed_at.to_rfc3339(),
                inst.updated_at.to_rfc3339(),
            ],
        )?;
        tx.commit()?;
        drop(conn);
        for path in remove_paths {
            if path.exists() {
                let _ = std::fs::remove_dir_all(path);
            }
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Verification runs
    // ---------------------------------------------------------------------

    pub fn add_verification_run(&self, run: &VerificationRun) -> Result<()> {
        let conn = self.lock()?;
        let checks = serde_json::to_string(&run.checks)?;
        conn.execute(
            "INSERT OR REPLACE INTO verification_runs (id, package_id, run_at, outcome, checks) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                run.id,
                run.package_id.as_str(),
                run.run_at.to_rfc3339(),
                outcome_to_str(run.outcome),
                checks,
            ],
        )?;
        Ok(())
    }

    pub fn list_verification_runs(&self, package_id: &str) -> Result<Vec<VerificationRun>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, package_id, run_at, outcome, checks FROM verification_runs WHERE package_id = ?1 ORDER BY run_at DESC",
        )?;
        let rows = stmt.query_map(params![package_id], |row| {
            let package_id: String = row.get(1)?;
            let run_at: String = row.get(2)?;
            let outcome: String = row.get(3)?;
            let checks_json: String = row.get(4)?;
            let checks: Vec<VerificationCheck> =
                serde_json::from_str(&checks_json).unwrap_or_default();
            Ok(VerificationRun {
                id: row.get(0)?,
                package_id: PackageId::new(package_id).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
                run_at: parse_dt(&run_at),
                outcome: outcome_from_str(&outcome),
                checks,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ---------------------------------------------------------------------
    // Activities
    // ---------------------------------------------------------------------

    pub fn add_activity(&self, activity: &Activity) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO activities (id, type, level, title, message, package_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                activity.id,
                activity.kind,
                activity.level,
                activity.title,
                activity.message,
                activity.package_id,
                activity.created_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Delete all activity entries and return how many were removed.
    pub fn clear_activities(&self) -> Result<usize> {
        let conn = self.lock()?;
        let n = conn.execute("DELETE FROM activities", [])?;
        Ok(n)
    }

    pub fn list_activities(&self, filter: &ActivityFilter) -> Result<Vec<Activity>> {
        let conn = self.lock()?;
        let mut sql = String::from(
            "SELECT id, type, level, title, message, package_id, created_at FROM activities WHERE 1=1",
        );
        let mut values: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(kind) = filter.kind.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND type = ?");
            values.push(kind.to_string().into());
        }
        if let Some(level) = filter.level.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND level = ?");
            values.push(level.to_string().into());
        }
        if let Some(pkg) = filter.package_id.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND package_id = ?");
            values.push(pkg.to_string().into());
        }
        if let Some(search) = filter.search.as_deref().filter(|s| !s.is_empty()) {
            sql.push_str(" AND (title LIKE ? OR IFNULL(message, '') LIKE ?)");
            let pattern = format!("%{search}%");
            values.push(pattern.clone().into());
            values.push(pattern.into());
        }
        sql.push_str(" ORDER BY created_at DESC, rowid DESC LIMIT ? OFFSET ?");
        let limit = filter.limit.unwrap_or(100).min(1000) as i64;
        let offset = filter.offset.unwrap_or(0) as i64;
        values.push(limit.into());
        values.push(offset.into());

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(values), |row| {
            let created_at: String = row.get(6)?;
            Ok(Activity {
                id: row.get(0)?,
                kind: row.get(1)?,
                level: row.get(2)?,
                title: row.get(3)?,
                message: row.get(4)?,
                package_id: row.get(5)?,
                created_at: parse_dt(&created_at),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ---------------------------------------------------------------------
    // Queue items
    // ---------------------------------------------------------------------

    fn map_queue_row(row: &Row<'_>) -> rusqlite::Result<QueueItemInfo> {
        let package_id: String = row.get(1)?;
        let state: String = row.get(3)?;
        let created_at: String = row.get(9)?;
        let updated_at: String = row.get(10)?;
        Ok(QueueItemInfo {
            id: row.get(0)?,
            package_id: PackageId::new(package_id).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
            version: row.get(2)?,
            state: QueueItemState::parse(&state),
            position: row.get(4)?,
            plan_id: row.get(5)?,
            is_dependency: row.get::<_, i64>(6)? != 0,
            error: row.get(7)?,
            attempts: row.get(8)?,
            created_at: parse_dt(&created_at),
            updated_at: parse_dt(&updated_at),
        })
    }

    pub fn list_queue_items(&self) -> Result<Vec<QueueItemInfo>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, package_id, version, state, position, plan_id, is_dependency, error, attempts, created_at, updated_at FROM queue_items ORDER BY position ASC, created_at ASC",
        )?;
        let rows = stmt.query_map([], Self::map_queue_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn get_queue_item(&self, id: &str) -> Result<Option<QueueItemInfo>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, package_id, version, state, position, plan_id, is_dependency, error, attempts, created_at, updated_at FROM queue_items WHERE id = ?1",
                params![id],
                Self::map_queue_row,
            )
            .optional()?;
        Ok(row)
    }

    pub fn insert_queue_item(&self, item: &QueueItemInfo) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO queue_items (id, package_id, version, state, position, plan_id, is_dependency, error, attempts, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                item.id,
                item.package_id.as_str(),
                item.version,
                item.state.as_str(),
                item.position,
                item.plan_id,
                item.is_dependency as i64,
                item.error,
                item.attempts,
                item.created_at.to_rfc3339(),
                item.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn update_queue_item_state(
        &self,
        id: &str,
        state: QueueItemState,
        error: Option<&str>,
        increment_attempts: bool,
    ) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE queue_items SET state = ?2, error = ?3, updated_at = ?4, attempts = attempts + ?5 WHERE id = ?1",
            params![
                id,
                state.as_str(),
                error,
                Utc::now().to_rfc3339(),
                i64::from(increment_attempts),
            ],
        )?;
        Ok(())
    }

    pub fn update_queue_positions(&self, items: &[(String, i64)]) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        for (id, pos) in items {
            tx.execute(
                "UPDATE queue_items SET position = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, pos, Utc::now().to_rfc3339()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_queue_item(&self, id: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM queue_items WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Clear finished items (completed/cancelled/failed) from the queue.
    pub fn clear_finished_queue_items(&self) -> Result<usize> {
        let conn = self.lock()?;
        let n = conn.execute(
            "DELETE FROM queue_items WHERE state IN ('completed', 'cancelled', 'failed')",
            [],
        )?;
        Ok(n)
    }

    /// On startup, items left in `running` state are reset to `pending`.
    pub fn reset_running_queue_items(&self) -> Result<usize> {
        let conn = self.lock()?;
        let n = conn.execute(
            "UPDATE queue_items SET state = 'pending', updated_at = ?1 WHERE state = 'running'",
            params![Utc::now().to_rfc3339()],
        )?;
        Ok(n)
    }

    pub fn next_queued_position(&self) -> Result<i64> {
        let conn = self.lock()?;
        let max: Option<i64> =
            conn.query_row("SELECT MAX(position) FROM queue_items", [], |r| r.get(0))?;
        Ok(max.unwrap_or(0) + 1)
    }

    /// Return the first pending item in queue order.
    pub fn next_pending_queue_item(&self) -> Result<Option<QueueItemInfo>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, package_id, version, state, position, plan_id, is_dependency, error, attempts, created_at, updated_at FROM queue_items WHERE state = 'pending' ORDER BY position ASC, created_at ASC LIMIT 1",
                [],
                Self::map_queue_row,
            )
            .optional()?;
        Ok(row)
    }

    pub fn queue_counts(&self) -> Result<(usize, usize, usize)> {
        let conn = self.lock()?;
        let count = |state: &str| -> Result<usize> {
            let n: i64 = conn.query_row(
                "SELECT COUNT(*) FROM queue_items WHERE state = ?1",
                params![state],
                |r| r.get(0),
            )?;
            Ok(n as usize)
        };
        Ok((count("pending")?, count("running")?, count("failed")?))
    }
}

fn configure_connection(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

fn migrate_connection(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 1 {
        conn.execute_batch(INITIAL_SCHEMA)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    conn.pragma_update(None, "application_id", APPLICATION_ID)?;
    Ok(())
}

/// True when the database is empty or contains exactly our schema tables and
/// columns. Foreign databases (for example the Electron app's schema, where
/// `installations.id` is an INTEGER) return false.
fn schema_is_compatible(conn: &Connection) -> Result<bool> {
    let tables: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    if tables.is_empty() {
        return Ok(true);
    }
    for (table, expected) in EXPECTED_SCHEMA {
        if !tables.iter().any(|name| name == table) {
            return Ok(false);
        }
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let columns: Vec<(String, String)> = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?.to_ascii_uppercase(),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if columns.len() != expected.len()
            || columns.iter().zip(expected.iter()).any(
                |((name, kind), (expected_name, expected_kind))| {
                    name != expected_name || kind != expected_kind
                },
            )
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

/// Move an incompatible database (and any SQLite WAL sidecars) aside to a
/// unique `.bak` name so a fresh database can be created at `path`.
fn backup_database_files(path: &Path) -> Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "database".to_string());
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut backup = parent.join(format!("{file_name}.bak"));
    let mut counter = 1u32;
    while backup.exists() {
        backup = parent.join(format!("{file_name}.bak.{counter}"));
        counter += 1;
    }
    std::fs::rename(path, &backup)?;
    for suffix in ["-wal", "-shm"] {
        let sidecar = sidecar_path(path, suffix);
        if sidecar.exists() {
            let sidecar_backup = sidecar_path(&backup, suffix);
            if std::fs::rename(&sidecar, &sidecar_backup).is_err() {
                let _ = std::fs::remove_file(&sidecar);
            }
        }
    }
    Ok(Some(backup))
}

fn parse_dt(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

pub fn outcome_to_str(outcome: VerificationOutcome) -> &'static str {
    match outcome {
        VerificationOutcome::Verified => "verified",
        VerificationOutcome::Partial => "partial",
        VerificationOutcome::Failed => "failed",
        VerificationOutcome::Unknown => "unknown",
    }
}

pub fn outcome_from_str(raw: &str) -> VerificationOutcome {
    match raw {
        "verified" => VerificationOutcome::Verified,
        "partial" => VerificationOutcome::Partial,
        "failed" => VerificationOutcome::Failed,
        _ => VerificationOutcome::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::PackageId;

    fn sample_installation(package: &str, version: &str) -> Installation {
        Installation {
            id: uuid::Uuid::new_v4().to_string(),
            package_id: PackageId::new(package).unwrap(),
            version: version.to_string(),
            method: "archive".to_string(),
            source: "catalogue".to_string(),
            install_dir: Some(format!("C:/tools/{package}/{version}")),
            detected_version: Some(version.to_string()),
            available_version: None,
            verification_status: "verified".to_string(),
            env_status: "applied".to_string(),
            is_active: true,
            installed_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn migrations_set_schema_version() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), 1);
        // Running migrate again is a no-op.
        db.migrate().unwrap();
        assert_eq!(db.schema_version().unwrap(), 1);
    }

    #[test]
    fn installation_crud_and_activation() {
        let db = Database::open_in_memory().unwrap();
        let first = sample_installation("ripgrep", "16.0.0");
        db.record_installation(&first).unwrap();
        assert_eq!(db.list_installations(true).unwrap().len(), 1);

        let second = sample_installation("ripgrep", "16.1.0");
        db.record_installation(&second).unwrap();
        assert_eq!(db.list_installations(false).unwrap().len(), 2);
        let active = db.get_active_installation("ripgrep").unwrap().unwrap();
        assert_eq!(active.version, "16.1.0");
        assert_eq!(db.list_installations(true).unwrap().len(), 1);

        let mut updated = active.clone();
        updated.verification_status = "failed".into();
        db.update_installation(&updated).unwrap();
        assert_eq!(
            db.get_installation(&active.id)
                .unwrap()
                .unwrap()
                .verification_status,
            "failed"
        );

        db.deactivate_package("ripgrep").unwrap();
        assert!(db.get_active_installation("ripgrep").unwrap().is_none());
        db.delete_installation(&second.id).unwrap();
        assert!(db.get_installation(&second.id).unwrap().is_none());
    }

    #[test]
    fn verification_runs_round_trip() {
        let db = Database::open_in_memory().unwrap();
        let run = VerificationRun {
            id: "run-1".into(),
            package_id: PackageId::new("fd").unwrap(),
            run_at: Utc::now(),
            outcome: VerificationOutcome::Verified,
            checks: vec![VerificationCheck {
                check_type: crate::types::CheckType::Command,
                name: "fd --version".into(),
                passed: true,
                evidence: Some("fd 10.5.2".into()),
                error: None,
                duration_ms: 12,
            }],
        };
        db.add_verification_run(&run).unwrap();
        let runs = db.list_verification_runs("fd").unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].outcome, VerificationOutcome::Verified);
        assert_eq!(runs[0].checks[0].name, "fd --version");
        assert!(db.list_verification_runs("nope").unwrap().is_empty());
    }

    #[test]
    fn activities_filter_and_search() {
        let db = Database::open_in_memory().unwrap();
        for (i, (kind, level, title)) in [
            ("install", "info", "Installed ripgrep"),
            ("error", "error", "Installation failed"),
            ("env", "info", "Updated PATH"),
        ]
        .into_iter()
        .enumerate()
        {
            db.add_activity(&Activity {
                id: format!("a{i}"),
                kind: kind.into(),
                level: level.into(),
                title: title.into(),
                message: Some("details".into()),
                package_id: Some("ripgrep".into()),
                created_at: Utc::now(),
            })
            .unwrap();
        }
        assert_eq!(
            db.list_activities(&ActivityFilter::default())
                .unwrap()
                .len(),
            3
        );
        let filter = ActivityFilter {
            kind: Some("env".into()),
            ..Default::default()
        };
        assert_eq!(db.list_activities(&filter).unwrap().len(), 1);
        let filter = ActivityFilter {
            search: Some("ripgrep".into()),
            ..Default::default()
        };
        assert_eq!(db.list_activities(&filter).unwrap().len(), 1);
        let filter = ActivityFilter {
            limit: Some(1),
            offset: Some(1),
            ..Default::default()
        };
        assert_eq!(db.list_activities(&filter).unwrap().len(), 1);
    }

    #[test]
    fn queue_operations() {
        let db = Database::open_in_memory().unwrap();
        let now = Utc::now();
        let item = QueueItemInfo {
            id: "q1".into(),
            package_id: PackageId::new("ripgrep").unwrap(),
            version: Some("16.0.0".into()),
            state: QueueItemState::Pending,
            position: db.next_queued_position().unwrap(),
            plan_id: Some("plan-1".into()),
            is_dependency: false,
            error: None,
            attempts: 0,
            created_at: now,
            updated_at: now,
        };
        db.insert_queue_item(&item).unwrap();
        let next = db.next_pending_queue_item().unwrap().unwrap();
        assert_eq!(next.id, "q1");
        db.update_queue_item_state("q1", QueueItemState::Running, None, true)
            .unwrap();
        assert!(db.next_pending_queue_item().unwrap().is_none());
        db.reset_running_queue_items().unwrap();
        assert!(db.next_pending_queue_item().unwrap().is_some());

        db.update_queue_item_state("q1", QueueItemState::Failed, Some("boom"), true)
            .unwrap();
        let (pending, running, failed) = db.queue_counts().unwrap();
        assert_eq!((pending, running, failed), (0, 0, 1));
        let cleared = db.clear_finished_queue_items().unwrap();
        assert_eq!(cleared, 1);
        assert!(db.list_queue_items().unwrap().is_empty());
    }

    #[test]
    fn legacy_foreign_database_is_backed_up_and_recreated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("devforge.db");
        {
            // Schema of the legacy Electron DevForge (INTEGER installation id).
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                r#"
                CREATE TABLE installations (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    package_id TEXT NOT NULL,
                    version TEXT NOT NULL,
                    method TEXT NOT NULL,
                    source TEXT NOT NULL,
                    install_dir TEXT,
                    status TEXT,
                    verification_status TEXT,
                    detected_version TEXT,
                    available_version TEXT,
                    env_status TEXT,
                    is_active INTEGER,
                    installed_at TEXT,
                    updated_at TEXT
                );
                CREATE TABLE verification_runs (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    package_id TEXT NOT NULL,
                    version TEXT,
                    transaction_id TEXT,
                    status TEXT,
                    started_at TEXT,
                    finished_at TEXT
                );
                INSERT INTO installations (package_id, version, method, source, is_active)
                    VALUES ('ripgrep', '16.0.0', 'archive', 'catalogue', 1);
                PRAGMA user_version = 1;
                "#,
            )
            .unwrap();
        }

        let db = Database::new(&path).unwrap();
        assert!(dir.path().join("devforge.db.bak").exists());
        // Fresh schema works and the stale foreign rows are not exposed.
        assert!(db.list_installations(true).unwrap().is_empty());
        let inst = sample_installation("ripgrep", "16.0.0");
        db.record_installation(&inst).unwrap();
        let loaded = db.list_installations(true).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, inst.id);
        // Opening again keeps the data and does not create another backup.
        drop(db);
        let db = Database::new(&path).unwrap();
        assert_eq!(db.list_installations(true).unwrap().len(), 1);
        assert!(!dir.path().join("devforge.db.bak.1").exists());
    }

    #[test]
    fn compatible_database_without_application_id_is_adopted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("devforge.db");
        {
            let db = Database::new(&path).unwrap();
            db.record_installation(&sample_installation("fd", "10.5.2"))
                .unwrap();
        }
        {
            let conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "application_id", 0).unwrap();
        }
        let db = Database::new(&path).unwrap();
        assert_eq!(db.list_installations(true).unwrap().len(), 1);
        assert!(!dir.path().join("devforge.db.bak").exists());
        let app_id: i32 = db
            .lock()
            .unwrap()
            .query_row("PRAGMA application_id", [], |row| row.get(0))
            .unwrap();
        assert_eq!(app_id, APPLICATION_ID);
    }
}
