//! Version parsing, comparison and constraint matching.
//!
//! Uses the `semver` crate where possible with a lenient numeric fallback for
//! non-semver versions (e.g. `17.12-4`, `21.0.13.102`, `3.12`).

use regex::Regex;
use std::cmp::Ordering;
use std::sync::LazyLock;

static VERSION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)v?(\d+\.\d+(?:\.\d+)?(?:[-+][0-9A-Za-z.-]+)?)").expect("valid regex")
});

/// Trim and strip a leading `v`/`V` from a version string.
pub fn normalize_version(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_string()
}

fn parse_semver_lenient(raw: &str) -> Option<semver::Version> {
    let norm = normalize_version(raw);
    if let Ok(v) = semver::Version::parse(&norm) {
        return Some(v);
    }
    // Add a missing patch segment ("3.12" -> "3.12.0").
    let (core, suffix) = match norm.find(['-', '+']) {
        Some(idx) => (&norm[..idx], &norm[idx..]),
        None => (norm.as_str(), ""),
    };
    let segments = core.split('.').count();
    if (segments == 1 || segments == 2)
        && core
            .split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        let padded = if segments == 1 {
            format!("{core}.0.0{suffix}")
        } else {
            format!("{core}.0{suffix}")
        };
        return semver::Version::parse(&padded).ok();
    }
    None
}

fn compare_numeric_segments(a: &str, b: &str) -> Ordering {
    let a = normalize_version(a);
    let b = normalize_version(b);
    let a_parts: Vec<&str> = a
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let b_parts: Vec<&str> = b
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let len = a_parts.len().max(b_parts.len());
    for i in 0..len {
        let pa = a_parts.get(i).copied();
        let pb = b_parts.get(i).copied();
        let ord = match (pa, pb) {
            (Some(pa), Some(pb)) => match (pa.parse::<u64>(), pb.parse::<u64>()) {
                (Ok(na), Ok(nb)) => na.cmp(&nb),
                (Ok(_), Err(_)) => Ordering::Greater,
                (Err(_), Ok(_)) => Ordering::Less,
                (Err(_), Err(_)) => pa.to_ascii_lowercase().cmp(&pb.to_ascii_lowercase()),
            },
            (Some(pa), None) => {
                if pa.parse::<u64>().map(|n| n == 0).unwrap_or(false) {
                    Ordering::Equal
                } else {
                    Ordering::Greater
                }
            }
            (None, Some(pb)) => {
                if pb.parse::<u64>().map(|n| n == 0).unwrap_or(false) {
                    Ordering::Equal
                } else {
                    Ordering::Less
                }
            }
            (None, None) => Ordering::Equal,
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    Ordering::Equal
}

/// Compare two version strings. Semver-aware with a lenient numeric fallback.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    match (parse_semver_lenient(a), parse_semver_lenient(b)) {
        (Some(va), Some(vb)) => va.cmp_precedence(&vb),
        _ => compare_numeric_segments(a, b),
    }
}

/// True if two versions are equivalent (`3.12` == `3.12.0`).
pub fn versions_equal(a: &str, b: &str) -> bool {
    compare_versions(a, b) == Ordering::Equal
}

/// True if `candidate` is newer than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    compare_versions(candidate, current) == Ordering::Greater
}

/// Return the highest version from an iterator of version strings.
pub fn highest_version<'a>(versions: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    versions
        .into_iter()
        .fold(None, |best: Option<&'a str>, v| match best {
            Some(b) if compare_versions(v, b) != Ordering::Greater => Some(b),
            _ => Some(v),
        })
}

/// Extract the first version-looking substring from command output.
pub fn extract_version(text: &str) -> Option<String> {
    VERSION_RE.captures(text).map(|c| c[1].to_string())
}

/// Check whether `version` satisfies a simple constraint expression.
///
/// Supported: `*`, exact/prefix (`3.12`, `3.12.1`), comparators (`>=1.2`, `<2.0`,
/// `=1.2.3`, `>`, `<=`), caret (`^1.2.3`), tilde (`~1.2.3`), and comma-separated
/// AND clauses (e.g. `>=3.10, <4`).
pub fn version_satisfies(version: &str, constraint: &str) -> bool {
    let constraint = constraint.trim();
    if constraint.is_empty() || constraint == "*" {
        return true;
    }
    constraint
        .split(',')
        .all(|clause| satisfy_clause(version, clause.trim()))
}

fn satisfy_clause(version: &str, clause: &str) -> bool {
    if clause.is_empty() || clause == "*" {
        return true;
    }
    let operators = [">=", "<=", "==", ">", "<", "=", "^", "~"];
    let (op, rest) = operators
        .iter()
        .find_map(|op| clause.strip_prefix(op).map(|rest| (*op, rest.trim())))
        .unwrap_or(("exact", clause));
    let ord = compare_versions(version, rest);
    match op {
        ">=" => ord != Ordering::Less,
        "<=" => ord != Ordering::Greater,
        ">" => ord == Ordering::Greater,
        "<" => ord == Ordering::Less,
        "=" | "==" => ord == Ordering::Equal,
        "^" => {
            if ord == Ordering::Less {
                return false;
            }
            let (vmaj, vmin, vpatch) = numeric_triplet(version);
            let (rmaj, rmin, rpatch) = numeric_triplet(rest);
            if rmaj > 0 {
                vmaj == rmaj
            } else if rmin > 0 {
                vmaj == 0 && vmin == rmin
            } else {
                vmaj == 0 && vmin == 0 && vpatch == rpatch
            }
        }
        "~" => {
            if ord == Ordering::Less {
                return false;
            }
            let (vmaj, vmin, _) = numeric_triplet(version);
            let (rmaj, rmin, _) = numeric_triplet(rest);
            vmaj == rmaj && vmin == rmin
        }
        _ => {
            // Plain prefix/exact match.
            let segments = normalize_version(rest).split('.').count();
            match segments {
                0 | 1 => {
                    numeric_triplet(version).0 == numeric_triplet(rest).0 && ord != Ordering::Less
                }
                2 => {
                    let (vmaj, vmin, _) = numeric_triplet(version);
                    let (rmaj, rmin, _) = numeric_triplet(rest);
                    vmaj == rmaj && vmin == rmin && ord != Ordering::Less
                }
                _ => ord == Ordering::Equal,
            }
        }
    }
}

fn numeric_triplet(v: &str) -> (u64, u64, u64) {
    let norm = normalize_version(v);
    let core = norm.split(['-', '+']).next().unwrap_or(&norm);
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparisons() {
        assert_eq!(compare_versions("1.2.3", "1.2.4"), Ordering::Less);
        assert_eq!(compare_versions("v2.0.0", "1.9.9"), Ordering::Greater);
        assert_eq!(compare_versions("3.12", "3.12.0"), Ordering::Equal);
        assert_eq!(compare_versions("1.0.0-alpha", "1.0.0"), Ordering::Less);
        assert_eq!(compare_versions("1.0.0+build1", "1.0.0"), Ordering::Equal);
    }

    #[test]
    fn non_semver_fallbacks() {
        assert_eq!(compare_versions("17.12-4", "17.12-3"), Ordering::Greater);
        assert_eq!(
            compare_versions("21.0.13.102", "21.0.13.9"),
            Ordering::Greater
        );
        assert_eq!(
            compare_versions("2024.01.15", "2024.1.1"),
            Ordering::Greater
        );
        assert_eq!(compare_versions("1.2.3.0", "1.2.3"), Ordering::Equal);
    }

    #[test]
    fn newest_and_equal() {
        assert!(is_newer("2.0.0", "1.0.0"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(versions_equal("3.12", "3.12.0"));
        assert_eq!(highest_version(["1.0.0", "3.0.0", "2.5.0"]), Some("3.0.0"));
        assert_eq!(highest_version(Vec::<&str>::new()), None);
    }

    #[test]
    fn extraction() {
        assert_eq!(
            extract_version("ripgrep 16.0.0 (rev abc)"),
            Some("16.0.0".into())
        );
        assert_eq!(extract_version("Python 3.13.17"), Some("3.13.17".into()));
        assert_eq!(extract_version("no version here"), None);
    }

    #[test]
    fn constraints() {
        assert!(version_satisfies("3.13.1", ">=3.10"));
        assert!(!version_satisfies("3.9.0", ">=3.10"));
        assert!(version_satisfies("3.13.1", ">=3.10, <4"));
        assert!(version_satisfies("1.2.9", "^1.2.3"));
        assert!(!version_satisfies("2.0.0", "^1.2.3"));
        assert!(version_satisfies("1.2.9", "~1.2.3"));
        assert!(!version_satisfies("1.3.0", "~1.2.3"));
        assert!(version_satisfies("3.12.4", "3.12"));
        assert!(!version_satisfies("3.11.9", "3.12"));
        assert!(version_satisfies("3.13.17", "*"));
        assert!(version_satisfies("1.2.3", "=1.2.3"));
    }
}
