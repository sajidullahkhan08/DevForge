//! Text normalization, fuzzy scoring and identity matching.

use crate::types::IdentityMatch;

/// Normalize text for matching: lowercase, replace non-alphanumerics with spaces,
/// collapse whitespace.
pub fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim_end().to_string()
}

/// Split normalized text into tokens.
pub fn tokenize(input: &str) -> Vec<String> {
    normalize_text(input)
        .split_whitespace()
        .map(|s| s.to_string())
        .collect()
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

fn similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let max_len = a.chars().count().max(b.chars().count());
    if max_len == 0 {
        return 0.0;
    }
    let dist = levenshtein(a, b);
    1.0 - (dist as f64 / max_len as f64)
}

/// Score how well `query` matches `target` (0.0 ..= 1.0).
///
/// Exact normalized match = 1.0, prefix = 0.9, substring = 0.75-0.85,
/// otherwise token-level fuzzy scoring.
pub fn score_text_match(query: &str, target: &str) -> f64 {
    let q = normalize_text(query);
    let t = normalize_text(target);
    if q.is_empty() || t.is_empty() {
        return 0.0;
    }
    if q == t {
        return 1.0;
    }
    if t.starts_with(&q) {
        let ratio = q.len() as f64 / t.len() as f64;
        return 0.9 + 0.05 * ratio;
    }
    if t.contains(&q) {
        let ratio = q.len() as f64 / t.len() as f64;
        return 0.75 + 0.1 * ratio;
    }
    let q_tokens = q.split_whitespace().collect::<Vec<_>>();
    let t_tokens = t.split_whitespace().collect::<Vec<_>>();
    if q_tokens.is_empty() || t_tokens.is_empty() {
        return 0.0;
    }
    let mut total = 0.0;
    for qt in &q_tokens {
        let best = t_tokens
            .iter()
            .map(|tt| {
                if tt == qt {
                    1.0
                } else if tt.starts_with(qt) || qt.starts_with(tt) {
                    0.85
                } else {
                    let s = similarity(qt, tt);
                    if s >= 0.6 {
                        s * 0.8
                    } else {
                        0.0
                    }
                }
            })
            .fold(0.0_f64, f64::max);
        total += best;
    }
    let score = total / q_tokens.len() as f64;
    (score * 0.85).min(0.72)
}

/// Match a text query against a set of known identities.
///
/// Each tuple is `(identity_id, searchable_text)`. Returns identities with a
/// score of at least 0.5, sorted by descending score.
pub fn match_identities(text: &str, identities: &[(String, String)]) -> Vec<IdentityMatch> {
    let mut matches: Vec<IdentityMatch> = identities
        .iter()
        .filter_map(|(id, haystack)| {
            // Score against each "|" separated alias and keep the best.
            let best = haystack
                .split('|')
                .map(|part| score_text_match(text, part.trim()))
                .fold(0.0_f64, f64::max);
            if best >= 0.5 {
                Some(IdentityMatch {
                    id: id.clone(),
                    score: best,
                })
            } else {
                None
            }
        })
        .collect();
    matches.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization() {
        assert_eq!(normalize_text("  Node.js   LTS!! "), "node js lts");
        assert_eq!(tokenize("Rust-Up"), vec!["rust", "up"]);
        assert_eq!(normalize_text(""), "");
    }

    #[test]
    fn scoring_tiers() {
        assert_eq!(score_text_match("python", "Python"), 1.0);
        assert!(score_text_match("py", "python") > 0.8);
        assert!(score_text_match("node", "node.js") > 0.7);
        assert!(score_text_match("rus", "rust") > 0.4);
        assert_eq!(score_text_match("zzzz", "python"), 0.0);
        assert_eq!(score_text_match("", "python"), 0.0);
    }

    #[test]
    fn identity_matching() {
        let ids = vec![
            ("python".to_string(), "python|python3|py".to_string()),
            ("nodejs".to_string(), "nodejs|node|npm".to_string()),
        ];
        let res = match_identities("py", &ids);
        assert_eq!(res[0].id, "python");
        let res = match_identities("node", &ids);
        assert_eq!(res[0].id, "nodejs");
        assert!(match_identities("unrelatedthing", &ids).is_empty());
    }
}
