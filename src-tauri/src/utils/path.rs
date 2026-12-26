//! PATH list manipulation and template helpers.

use std::path::{Path, PathBuf};

use crate::types::PathStrategy;

/// Expand `{install_dir}` (and `{home}`) placeholders in a template string.
pub fn expand_template(template: &str, install_dir: &Path) -> String {
    let install = install_dir.to_string_lossy();
    let mut out = template.replace("{install_dir}", &install);
    if let Some(home) = dirs::home_dir() {
        out = out.replace("{home}", &home.to_string_lossy());
    }
    out
}

/// Resolve a templated path into a `PathBuf`.
pub fn resolve_path(template: &str, install_dir: &Path) -> PathBuf {
    let expanded = expand_template(template, install_dir);
    // Normalize separators for the current platform.
    if cfg!(windows) {
        PathBuf::from(expanded.replace('/', "\\"))
    } else {
        PathBuf::from(expanded.replace('\\', "/"))
    }
}

/// Split a raw PATH value into entries.
pub fn split_path_list(value: &str) -> Vec<String> {
    std::env::split_paths(value)
        .map(|p| p.to_string_lossy().to_string())
        .filter(|s| !s.trim().is_empty())
        .collect()
}

/// Join PATH entries into a raw PATH value.
pub fn join_path_list(entries: &[String]) -> String {
    let paths: Vec<PathBuf> = entries.iter().map(PathBuf::from).collect();
    std::env::join_paths(paths)
        .map(|os| os.to_string_lossy().to_string())
        .unwrap_or_else(|_| entries.join(if cfg!(windows) { ";" } else { ":" }))
}

/// Comparison key for a PATH entry (case-insensitive on Windows, trailing slash stripped).
pub fn path_key(entry: &str) -> String {
    let trimmed = entry.trim().trim_matches('"');
    let trimmed = if trimmed.len() > 3 || !cfg!(windows) {
        trimmed.trim_end_matches(['\\', '/'])
    } else {
        trimmed
    };
    if cfg!(windows) {
        trimmed.replace('/', "\\").to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}

/// Deduplicate PATH entries while preserving order (first occurrence wins).
pub fn dedupe_paths(entries: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        let trimmed = entry.trim().trim_matches('"').to_string();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(path_key(&trimmed)) {
            out.push(trimmed);
        }
    }
    out
}

/// Add entries to a PATH list according to the strategy.
/// Returns the new list plus the entries that were actually added.
pub fn add_path_entries(
    existing: &[String],
    entries: &[String],
    strategy: PathStrategy,
) -> (Vec<String>, Vec<String>) {
    let existing_keys: std::collections::HashSet<String> =
        existing.iter().map(|e| path_key(e)).collect();
    let mut added = Vec::new();
    for entry in entries {
        let trimmed = entry.trim().trim_matches('"').to_string();
        if trimmed.is_empty() {
            continue;
        }
        let key = path_key(&trimmed);
        if !existing_keys.contains(&key) && !added.iter().any(|a: &String| path_key(a) == key) {
            added.push(trimmed);
        }
    }
    let mut out = existing.to_vec();
    match strategy {
        PathStrategy::Append => out.extend(added.iter().cloned()),
        PathStrategy::Prepend => {
            let mut new_list = added.clone();
            new_list.extend(out);
            out = new_list;
        }
    }
    (out, added)
}

/// Remove entries from a PATH list (by comparison key).
pub fn remove_path_entries(existing: &[String], to_remove: &[String]) -> Vec<String> {
    let remove_keys: std::collections::HashSet<String> =
        to_remove.iter().map(|e| path_key(e)).collect();
    existing
        .iter()
        .filter(|e| !remove_keys.contains(&path_key(e)))
        .cloned()
        .collect()
}

/// Replace the file name extension helper used in command resolution.
pub fn executable_names(base: &str) -> Vec<String> {
    if cfg!(windows) {
        let exts = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
        let mut names = vec![base.to_string()];
        for ext in exts.split(';').filter(|e| !e.trim().is_empty()) {
            let ext = ext.trim().to_ascii_lowercase();
            names.push(format!("{base}{ext}"));
            names.push(format!("{base}{}", ext.to_ascii_uppercase()));
        }
        names
    } else {
        vec![base.to_string()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_expansion() {
        let dir = Path::new("C:/DevForge/tools/rg/1.0");
        let out = expand_template("{install_dir}/bin", dir);
        assert!(out.contains("rg"));
        assert!(out.ends_with("/bin"));
        assert!(expand_template("plain/path", dir) == "plain/path");
    }

    #[test]
    fn path_lists_round_trip() {
        let entries = vec!["/opt/devforge/a".to_string(), "/opt/devforge/b".to_string()];
        let joined = join_path_list(&entries);
        let split = split_path_list(&joined);
        assert_eq!(split, entries);
    }

    #[test]
    fn dedupe_and_add() {
        // Same entry with a trailing separator dedupes on every platform.
        let existing = vec![
            "/opt/devforge/a".to_string(),
            "/opt/devforge/a/".to_string(),
            "/opt/devforge/b".to_string(),
        ];
        let deduped = dedupe_paths(existing);
        assert_eq!(
            deduped,
            vec!["/opt/devforge/a".to_string(), "/opt/devforge/b".to_string()]
        );

        let (out, added) = add_path_entries(
            &deduped,
            &["/opt/devforge/b".to_string(), "/opt/devforge/c".to_string()],
            PathStrategy::Append,
        );
        assert_eq!(added, vec!["/opt/devforge/c".to_string()]);
        assert_eq!(out.len(), 3);

        let (out, added) = add_path_entries(
            &deduped,
            &["/opt/devforge/c".to_string()],
            PathStrategy::Prepend,
        );
        assert_eq!(added.len(), 1);
        assert_eq!(out[0], "/opt/devforge/c");
    }

    #[test]
    fn remove_entries() {
        let existing = vec![
            "/opt/devforge/a".to_string(),
            "/opt/devforge/a/".to_string(),
            "/opt/devforge/b".to_string(),
        ];
        let out = remove_path_entries(&existing, &["/opt/devforge/a/".to_string()]);
        assert_eq!(out, vec!["/opt/devforge/b".to_string()]);
    }
}
