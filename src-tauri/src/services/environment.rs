//! Environment management service: preview/dry-run, apply with automatic
//! backups, revert, and PATH/variable helpers.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use crate::error::{AppError, Result};
use crate::platform::Platform;
use crate::types::{
    ChangeType, EnvBackupInfo, EnvChange, EnvMutation, EnvPreview, EnvScope, PathStrategy,
    PreviewOutcome,
};
use crate::utils::path::{
    add_path_entries, dedupe_paths, join_path_list, remove_path_entries, split_path_list,
};

static ENV_NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").expect("valid regex"));

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EnvBackupEntry {
    scope: EnvScope,
    name: String,
    value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EnvBackupFile {
    id: String,
    scope: EnvScope,
    created_at: chrono::DateTime<chrono::Utc>,
    description: Option<String>,
    entries: Vec<EnvBackupEntry>,
}

#[derive(Debug, Clone)]
struct PlannedWrite {
    scope: EnvScope,
    name: String,
    old_value: Option<String>,
    new_value: Option<String>,
}

#[derive(Debug)]
struct Slot {
    scope: EnvScope,
    name: String,
    original: Option<String>,
    current: Option<String>,
}

/// Manages PATH and environment variables with preview, backup and revert.
pub struct EnvironmentService {
    platform: Arc<dyn Platform>,
    backup_dir: PathBuf,
}

impl EnvironmentService {
    pub fn new(platform: Arc<dyn Platform>, backup_dir: PathBuf) -> Self {
        Self {
            platform,
            backup_dir,
        }
    }

    pub fn platform(&self) -> &Arc<dyn Platform> {
        &self.platform
    }

    pub fn backup_dir(&self) -> &PathBuf {
        &self.backup_dir
    }

    pub fn get_path(&self, scope: EnvScope) -> Result<Vec<String>> {
        self.platform.get_path(scope)
    }

    pub fn set_path(&self, scope: EnvScope, entries: &[String]) -> Result<()> {
        self.platform.set_path(scope, entries)
    }

    pub fn get_variable(&self, scope: EnvScope, name: &str) -> Result<Option<String>> {
        self.platform.get_env_var(scope, name)
    }

    pub fn set_variable(&self, scope: EnvScope, name: &str, value: &str) -> Result<()> {
        validate_env_name(name)?;
        validate_env_value(value)?;
        self.platform.set_env_var(scope, name, value)
    }

    pub fn remove_variable(&self, scope: EnvScope, name: &str) -> Result<()> {
        validate_env_name(name)?;
        self.platform.remove_env_var(scope, name)
    }

    /// Compute the effect of a list of mutations without touching the system.
    pub fn preview(&self, mutations: Vec<EnvMutation>) -> Result<EnvPreview> {
        let (changes, _) = self.simulate(&mutations)?;
        let outcome = if mutations.is_empty() {
            PreviewOutcome::NoChanges
        } else if changes.is_empty() {
            PreviewOutcome::AlreadySatisfied
        } else {
            PreviewOutcome::Applied
        };
        Ok(EnvPreview { changes, outcome })
    }

    /// Apply mutations, creating a backup first when anything changes.
    pub fn apply(&self, mutations: Vec<EnvMutation>) -> Result<EnvPreview> {
        let (changes, writes) = self.simulate(&mutations)?;
        if mutations.is_empty() {
            return Ok(EnvPreview {
                changes,
                outcome: PreviewOutcome::NoChanges,
            });
        }
        if writes.is_empty() {
            return Ok(EnvPreview {
                changes,
                outcome: PreviewOutcome::AlreadySatisfied,
            });
        }

        let backup = self.create_backup(&writes, "Environment update")?;
        let mut applied: Vec<PlannedWrite> = Vec::new();
        for write in &writes {
            let result = match &write.new_value {
                Some(value) => self.platform.set_env_var(write.scope, &write.name, value),
                None => self.platform.remove_env_var(write.scope, &write.name),
            };
            if let Err(err) = result {
                // Best-effort rollback of everything applied so far.
                for done in applied.iter().rev() {
                    let _ = match &done.old_value {
                        Some(value) => self.platform.set_env_var(done.scope, &done.name, value),
                        None => self.platform.remove_env_var(done.scope, &done.name),
                    };
                }
                let _ = self.delete_backup_file(&backup.id);
                return Err(err);
            }
            applied.push(write.clone());
        }
        Ok(EnvPreview {
            changes,
            outcome: PreviewOutcome::Applied,
        })
    }

    /// Restore the environment snapshot stored under `backup_id`.
    pub fn revert(&self, backup_id: &str) -> Result<()> {
        validate_backup_id(backup_id)?;
        let backup = self.read_backup(backup_id)?;
        for entry in &backup.entries {
            match &entry.value {
                Some(value) => self.platform.set_env_var(entry.scope, &entry.name, value)?,
                None => self.platform.remove_env_var(entry.scope, &entry.name)?,
            }
        }
        self.delete_backup_file(backup_id)?;
        Ok(())
    }

    /// List stored environment backups, newest first.
    pub fn list_backups(&self) -> Result<Vec<EnvBackupInfo>> {
        let mut out = Vec::new();
        let entries = match std::fs::read_dir(&self.backup_dir) {
            Ok(e) => e,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(err) => return Err(err.into()),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(file) = serde_json::from_str::<EnvBackupFile>(&raw) {
                    out.push(EnvBackupInfo {
                        id: file.id,
                        scope: file.scope,
                        created_at: file.created_at,
                        description: file.description,
                    });
                }
            }
        }
        out.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    fn simulate(&self, mutations: &[EnvMutation]) -> Result<(Vec<EnvChange>, Vec<PlannedWrite>)> {
        let mut slots: HashMap<(EnvScope, String), Slot> = HashMap::new();
        let mut order: Vec<(EnvScope, String)> = Vec::new();

        // Validate and prepare every mutation before touching slots.
        for mutation in mutations {
            match mutation {
                EnvMutation::SetVariable { name, value, .. } => {
                    validate_env_name(name)?;
                    validate_env_value(value)?;
                }
                EnvMutation::RemoveVariable { name, .. } => validate_env_name(name)?,
                EnvMutation::AddPath { entries, .. } | EnvMutation::RemovePath { entries, .. } => {
                    for entry in entries {
                        validate_path_entry(entry)?;
                    }
                }
                EnvMutation::DedupePath { .. } => {}
            }
        }

        fn ensure<'a>(
            platform: &dyn Platform,
            slots: &'a mut HashMap<(EnvScope, String), Slot>,
            order: &mut Vec<(EnvScope, String)>,
            scope: EnvScope,
            name: &str,
        ) -> Result<&'a mut Slot> {
            let key = (scope, name.to_ascii_uppercase());
            if !slots.contains_key(&key) {
                let original = platform.get_env_var(scope, name)?;
                slots.insert(
                    key.clone(),
                    Slot {
                        scope,
                        name: name.to_string(),
                        original: original.clone(),
                        current: original,
                    },
                );
                order.push(key.clone());
            }
            Ok(slots.get_mut(&key).expect("slot was just inserted"))
        }

        for mutation in mutations {
            match mutation {
                EnvMutation::SetVariable { scope, name, value } => {
                    let slot = ensure(&*self.platform, &mut slots, &mut order, *scope, name)?;
                    slot.current = Some(value.clone());
                }
                EnvMutation::RemoveVariable { scope, name } => {
                    let slot = ensure(&*self.platform, &mut slots, &mut order, *scope, name)?;
                    slot.current = None;
                }
                EnvMutation::AddPath {
                    scope,
                    entries,
                    strategy,
                } => {
                    let slot = ensure(&*self.platform, &mut slots, &mut order, *scope, "PATH")?;
                    let existing = split_path_list(slot.current.as_deref().unwrap_or(""));
                    let (new_list, added) = add_path_entries(
                        &existing,
                        entries,
                        strategy.unwrap_or(PathStrategy::Append),
                    );
                    if !added.is_empty() {
                        slot.current = Some(join_path_list(&new_list));
                    }
                }
                EnvMutation::RemovePath { scope, entries } => {
                    let slot = ensure(&*self.platform, &mut slots, &mut order, *scope, "PATH")?;
                    if let Some(current) = &slot.current {
                        let existing = split_path_list(current);
                        let new_list = remove_path_entries(&existing, entries);
                        if new_list != existing {
                            slot.current = if new_list.is_empty() {
                                None
                            } else {
                                Some(join_path_list(&new_list))
                            };
                        }
                    }
                }
                EnvMutation::DedupePath { scope } => {
                    let slot = ensure(&*self.platform, &mut slots, &mut order, *scope, "PATH")?;
                    if let Some(current) = &slot.current {
                        let existing = split_path_list(current);
                        let deduped = dedupe_paths(existing.clone());
                        if deduped != existing {
                            slot.current = Some(join_path_list(&deduped));
                        }
                    }
                }
            }
        }

        let mut changes = Vec::new();
        let mut writes = Vec::new();
        for key in order {
            let Some(slot) = slots.get(&key) else {
                continue;
            };
            if slot.original == slot.current {
                continue;
            }
            let change_type = match (&slot.original, &slot.current) {
                (None, Some(_)) => ChangeType::Added,
                (Some(_), None) => ChangeType::Removed,
                _ => ChangeType::Modified,
            };
            changes.push(EnvChange {
                change_type,
                scope: slot.scope,
                name: slot.name.clone(),
                old_value: slot.original.clone(),
                new_value: slot.current.clone(),
            });
            writes.push(PlannedWrite {
                scope: slot.scope,
                name: slot.name.clone(),
                old_value: slot.original.clone(),
                new_value: slot.current.clone(),
            });
        }
        Ok((changes, writes))
    }

    fn create_backup(&self, writes: &[PlannedWrite], description: &str) -> Result<EnvBackupFile> {
        std::fs::create_dir_all(&self.backup_dir)?;
        let id = uuid::Uuid::new_v4().to_string();
        let file = EnvBackupFile {
            id: id.clone(),
            scope: writes.first().map(|w| w.scope).unwrap_or(EnvScope::User),
            created_at: chrono::Utc::now(),
            description: Some(description.to_string()),
            entries: writes
                .iter()
                .map(|w| EnvBackupEntry {
                    scope: w.scope,
                    name: w.name.clone(),
                    value: w.old_value.clone(),
                })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&file)?;
        std::fs::write(self.backup_dir.join(format!("{id}.json")), json)?;
        Ok(file)
    }

    fn read_backup(&self, backup_id: &str) -> Result<EnvBackupFile> {
        let path = self.backup_dir.join(format!("{backup_id}.json"));
        if !path.exists() {
            return Err(AppError::NotFound(format!(
                "environment backup '{backup_id}' was not found"
            )));
        }
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    fn delete_backup_file(&self, backup_id: &str) -> Result<()> {
        let path = self.backup_dir.join(format!("{backup_id}.json"));
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}

fn validate_env_name(name: &str) -> Result<()> {
    if !ENV_NAME_RE.is_match(name) {
        return Err(AppError::Validation(format!(
            "invalid environment variable name '{name}'"
        )));
    }
    Ok(())
}

fn validate_env_value(value: &str) -> Result<()> {
    if value.contains('\0') || value.contains('\n') || value.contains('\r') {
        return Err(AppError::Validation(
            "environment variable value must not contain NUL or newlines".into(),
        ));
    }
    Ok(())
}

fn validate_path_entry(entry: &str) -> Result<()> {
    if entry.trim().is_empty()
        || entry.contains('\0')
        || entry.contains('\n')
        || entry.contains('\r')
    {
        return Err(AppError::Validation(format!(
            "invalid PATH entry '{entry}'"
        )));
    }
    Ok(())
}

fn validate_backup_id(id: &str) -> Result<()> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::Validation(format!("invalid backup id '{id}'")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::InMemoryPlatform;

    fn setup() -> (Arc<InMemoryPlatform>, EnvironmentService, tempfile::TempDir) {
        let platform = Arc::new(InMemoryPlatform::new());
        let dir = tempfile::tempdir().unwrap();
        let service = EnvironmentService::new(platform.clone(), dir.path().join("backups"));
        (platform, service, dir)
    }

    /// Build a raw PATH string using the current platform's separator.
    fn joined(entries: &[&str]) -> String {
        let owned: Vec<String> = entries.iter().map(|entry| entry.to_string()).collect();
        crate::utils::path::join_path_list(&owned)
    }

    #[test]
    fn preview_is_non_destructive_and_reports_changes() {
        let (platform, svc, _dir) = setup();
        let initial = joined(&["/opt/Windows", "/opt/Windows"]);
        platform
            .set_env_var(EnvScope::User, "PATH", &initial)
            .unwrap();
        let preview = svc
            .preview(vec![
                EnvMutation::AddPath {
                    scope: EnvScope::User,
                    entries: vec!["/opt/Tools".into(), "/opt/Windows/".into()],
                    strategy: Some(PathStrategy::Append),
                },
                EnvMutation::SetVariable {
                    scope: EnvScope::User,
                    name: "DEVFORGE_HOME".into(),
                    value: "/opt/DevForge".into(),
                },
            ])
            .unwrap();
        assert_eq!(preview.outcome, PreviewOutcome::Applied);
        let expected = joined(&["/opt/Windows", "/opt/Windows", "/opt/Tools"]);
        assert!(preview.changes.iter().any(|c| c.name == "PATH"
            && c.change_type == ChangeType::Modified
            && c.new_value.as_deref() == Some(expected.as_str())));
        assert!(preview
            .changes
            .iter()
            .any(|c| c.name == "DEVFORGE_HOME" && c.change_type == ChangeType::Added));
        // Nothing changed on the platform yet.
        assert_eq!(
            platform
                .get_env_var(EnvScope::User, "DEVFORGE_HOME")
                .unwrap(),
            None
        );
        assert_eq!(
            platform
                .get_env_var(EnvScope::User, "PATH")
                .unwrap()
                .as_deref(),
            Some(initial.as_str())
        );
        assert!(svc.list_backups().unwrap().is_empty());
    }

    #[test]
    fn apply_creates_backup_and_revert_restores() {
        let (platform, svc, _dir) = setup();
        let initial = joined(&["/opt/Windows"]);
        platform
            .set_env_var(EnvScope::User, "PATH", &initial)
            .unwrap();
        platform
            .set_env_var(EnvScope::User, "EXISTING", "old")
            .unwrap();

        let preview = svc
            .apply(vec![
                EnvMutation::AddPath {
                    scope: EnvScope::User,
                    entries: vec!["/opt/Tools/bin".into()],
                    strategy: Some(PathStrategy::Prepend),
                },
                EnvMutation::SetVariable {
                    scope: EnvScope::User,
                    name: "EXISTING".into(),
                    value: "new".into(),
                },
                EnvMutation::RemoveVariable {
                    scope: EnvScope::User,
                    name: "GONE".into(),
                },
            ])
            .unwrap();
        assert_eq!(preview.outcome, PreviewOutcome::Applied);
        let expected = joined(&["/opt/Tools/bin", "/opt/Windows"]);
        assert_eq!(
            platform
                .get_env_var(EnvScope::User, "PATH")
                .unwrap()
                .as_deref(),
            Some(expected.as_str())
        );
        assert_eq!(
            platform
                .get_env_var(EnvScope::User, "EXISTING")
                .unwrap()
                .as_deref(),
            Some("new")
        );
        let backups = svc.list_backups().unwrap();
        assert_eq!(backups.len(), 1);
        let backup_id = backups[0].id.clone();

        svc.revert(&backup_id).unwrap();
        assert_eq!(
            platform
                .get_env_var(EnvScope::User, "PATH")
                .unwrap()
                .as_deref(),
            Some(initial.as_str())
        );
        assert_eq!(
            platform
                .get_env_var(EnvScope::User, "EXISTING")
                .unwrap()
                .as_deref(),
            Some("old")
        );
        assert!(svc.list_backups().unwrap().is_empty());
    }

    #[test]
    fn already_satisfied_is_a_noop_without_backup() {
        let (platform, svc, _dir) = setup();
        platform
            .set_env_var(
                EnvScope::User,
                "PATH",
                &joined(&["/opt/Tools", "/opt/Windows"]),
            )
            .unwrap();
        platform
            .set_env_var(EnvScope::User, "SAME", "value")
            .unwrap();
        let preview = svc
            .apply(vec![
                EnvMutation::AddPath {
                    scope: EnvScope::User,
                    entries: vec!["/opt/Tools/".into()],
                    strategy: None,
                },
                EnvMutation::SetVariable {
                    scope: EnvScope::User,
                    name: "SAME".into(),
                    value: "value".into(),
                },
                EnvMutation::RemoveVariable {
                    scope: EnvScope::User,
                    name: "MISSING".into(),
                },
            ])
            .unwrap();
        assert_eq!(preview.outcome, PreviewOutcome::AlreadySatisfied);
        assert!(preview.changes.is_empty());
        assert!(svc.list_backups().unwrap().is_empty());

        let empty = svc.apply(vec![]).unwrap();
        assert_eq!(empty.outcome, PreviewOutcome::NoChanges);
    }

    #[test]
    fn remove_and_dedupe_path() {
        let (platform, svc, _dir) = setup();
        platform
            .set_env_var(
                EnvScope::User,
                "PATH",
                &joined(&["/opt/A", "/opt/B", "/opt/A"]),
            )
            .unwrap();
        let preview = svc
            .preview(vec![
                EnvMutation::RemovePath {
                    scope: EnvScope::User,
                    entries: vec!["/opt/B/".into()],
                },
                EnvMutation::DedupePath {
                    scope: EnvScope::User,
                },
            ])
            .unwrap();
        let path = preview.changes.iter().find(|c| c.name == "PATH").unwrap();
        assert_eq!(
            path.new_value.as_deref(),
            Some(joined(&["/opt/A"]).as_str())
        );
        assert_eq!(path.change_type, ChangeType::Modified);
    }

    #[test]
    fn scope_is_isolated() {
        let (platform, svc, _dir) = setup();
        let system_path = joined(&["/opt/System"]);
        platform
            .set_env_var(EnvScope::System, "PATH", &system_path)
            .unwrap();
        svc.apply(vec![EnvMutation::AddPath {
            scope: EnvScope::User,
            entries: vec!["/opt/UserTools".into()],
            strategy: None,
        }])
        .unwrap();
        assert_eq!(
            platform
                .get_env_var(EnvScope::System, "PATH")
                .unwrap()
                .as_deref(),
            Some(system_path.as_str())
        );
        assert_eq!(
            svc.get_path(EnvScope::User).unwrap(),
            vec!["/opt/UserTools".to_string()]
        );
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        let (_platform, svc, _dir) = setup();
        assert!(svc
            .preview(vec![EnvMutation::SetVariable {
                scope: EnvScope::User,
                name: "BAD NAME".into(),
                value: "x".into(),
            }])
            .is_err());
        assert!(svc
            .preview(vec![EnvMutation::SetVariable {
                scope: EnvScope::User,
                name: "1BAD".into(),
                value: "x".into(),
            }])
            .is_err());
        assert!(svc
            .preview(vec![EnvMutation::SetVariable {
                scope: EnvScope::User,
                name: "GOOD".into(),
                value: "line1\nline2".into(),
            }])
            .is_err());
        assert!(svc
            .preview(vec![EnvMutation::AddPath {
                scope: EnvScope::User,
                entries: vec!["  ".into()],
                strategy: None,
            }])
            .is_err());
        assert!(matches!(
            svc.revert("../evil"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            svc.revert("missing-id"),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn variable_helpers() {
        let (platform, svc, _dir) = setup();
        svc.set_variable(EnvScope::User, "FOO", "bar").unwrap();
        assert_eq!(
            svc.get_variable(EnvScope::User, "FOO").unwrap().as_deref(),
            Some("bar")
        );
        svc.set_path(EnvScope::User, &["/opt/X".into(), "/opt/Y".into()])
            .unwrap();
        assert_eq!(
            svc.get_path(EnvScope::User).unwrap(),
            vec!["/opt/X", "/opt/Y"]
        );
        svc.remove_variable(EnvScope::User, "FOO").unwrap();
        assert_eq!(platform.get_env_var(EnvScope::User, "FOO").unwrap(), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_platform_reads_real_path() {
        let platform = crate::platform::current_platform();
        assert_eq!(platform.name(), "windows");
        let entries = platform.get_path(EnvScope::User).unwrap();
        // Reading must never fail; the user PATH may legitimately be empty.
        let _ = entries;
        let system = platform.get_path(EnvScope::System).unwrap();
        assert!(!system.is_empty(), "system PATH should not be empty");
    }
}
