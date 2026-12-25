//! Discovery service: identity-aware search, ranking, version resolution and
//! an in-memory search cache across the curated catalogue (and, once
//! implemented, WinGet results merged in by the platform layer).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use crate::error::Result;
use crate::services::registry::RegistryService;
use crate::types::{
    Architecture, DiscoveryResult, InstallationMethod, MatchTier, OsFamily, PackageCategory,
    PackageDefinition, RefreshResult, SearchResponse, SourceRef, SourceType, VersionInfo,
};
use crate::utils::text::{normalize_text, score_text_match};
use crate::utils::version::compare_versions;

const MAX_CACHE_ENTRIES: usize = 64;

#[derive(Debug, Clone)]
struct CacheEntry {
    response: SearchResponse,
}

/// Search and ranking service backed by the registry.
pub struct DiscoveryService {
    registry: Arc<RegistryService>,
    cache: RwLock<HashMap<String, CacheEntry>>,
    os: OsFamily,
    arch: Architecture,
}

impl DiscoveryService {
    pub fn new(registry: Arc<RegistryService>) -> Self {
        Self {
            registry,
            cache: RwLock::new(HashMap::new()),
            os: OsFamily::current(),
            arch: Architecture::current(),
        }
    }

    /// Construct a service with an explicit target platform (for tests).
    pub fn with_platform(registry: Arc<RegistryService>, os: OsFamily, arch: Architecture) -> Self {
        Self {
            registry,
            cache: RwLock::new(HashMap::new()),
            os,
            arch,
        }
    }

    pub fn registry(&self) -> &Arc<RegistryService> {
        &self.registry
    }

    /// Search packages, rank them by relevance and attach resolved versions.
    pub fn search(&self, query: &str) -> Result<SearchResponse> {
        self.search_filtered(query, None)
    }

    /// Search with an optional category filter.
    pub fn search_filtered(
        &self,
        query: &str,
        category: Option<PackageCategory>,
    ) -> Result<SearchResponse> {
        let started = Instant::now();
        let trimmed = query.trim();
        let cache_key = format!(
            "{}|{}",
            normalize_text(trimmed),
            category.map(|c| c.label()).unwrap_or("")
        );
        if let Ok(cache) = self.cache.read() {
            if let Some(entry) = cache.get(&cache_key) {
                let mut response = entry.response.clone();
                response.cached = true;
                response.took_ms = started.elapsed().as_millis() as u64;
                return Ok(response);
            }
        }

        let packages = self.registry.list(category);
        let empty_query = trimmed.is_empty();
        let mut results: Vec<DiscoveryResult> = Vec::new();
        for pkg in packages {
            if !pkg.has_installable_version(self.os, self.arch) {
                continue;
            }
            let (score, tier) = if empty_query {
                (0.5, MatchTier::Partial)
            } else {
                match score_package(trimmed, &pkg) {
                    Some(scored) if scored.0 >= 0.3 => scored,
                    _ => continue,
                }
            };
            results.push(build_result(&pkg, score, tier, self.os, self.arch));
        }
        if empty_query {
            results.sort_by(|a, b| {
                a.package
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.package.name.to_ascii_lowercase())
                    .then_with(|| a.package.id.cmp(&b.package.id))
            });
        } else {
            results.sort_by(|a, b| {
                b.score
                    .total_cmp(&a.score)
                    .then_with(|| a.package.id.cmp(&b.package.id))
            });
        }
        let total = results.len();
        let response = SearchResponse {
            query: trimmed.to_string(),
            results,
            total,
            took_ms: started.elapsed().as_millis() as u64,
            cached: false,
        };
        if let Ok(mut cache) = self.cache.write() {
            if cache.len() >= MAX_CACHE_ENTRIES {
                cache.clear();
            }
            cache.insert(
                cache_key,
                CacheEntry {
                    response: response.clone(),
                },
            );
        }
        Ok(response)
    }

    /// Look up a single package definition by id or alias.
    pub fn get_package(&self, id: &str) -> Option<PackageDefinition> {
        self.registry.get(id).or_else(|| {
            let needle = normalize_text(id);
            self.registry.packages().into_iter().find(|p| {
                p.aliases.iter().any(|a| normalize_text(a) == needle)
                    || normalize_text(&p.name) == needle
            })
        })
    }

    /// Reload the embedded catalogue and clear the search cache.
    pub fn refresh(&self) -> Result<RefreshResult> {
        let started = Instant::now();
        self.registry.reload_embedded()?;
        if let Ok(mut cache) = self.cache.write() {
            cache.clear();
        }
        Ok(RefreshResult {
            packages_loaded: self.registry.package_count(),
            profiles_loaded: self.registry.profile_count(),
            duration_ms: started.elapsed().as_millis() as u64,
        })
    }

    /// Canonical identities known to the catalogue, used for identity matching
    /// (e.g. from manifests or WinGet names).
    pub fn identity_texts(&self) -> Vec<(String, String)> {
        self.registry
            .packages()
            .into_iter()
            .map(|p| {
                let mut parts = vec![p.id.to_string(), p.name];
                parts.extend(p.aliases);
                (p.id.to_string(), parts.join("|"))
            })
            .collect()
    }

    /// Clear the search cache.
    pub fn clear_cache(&self) {
        if let Ok(mut cache) = self.cache.write() {
            cache.clear();
        }
    }
}

/// Score a package against a query.
/// Returns `(score, tier)` or `None` when nothing matches.
pub fn score_package(query: &str, pkg: &PackageDefinition) -> Option<(f64, MatchTier)> {
    let q = normalize_text(query);
    if q.is_empty() {
        return Some((0.5, MatchTier::Partial));
    }
    let id = normalize_text(pkg.id.as_str());
    let name = normalize_text(&pkg.name);

    if q == id || q == name {
        return Some((1.0, MatchTier::Exact));
    }

    // Alias exact match (an alias is a known alternative identity).
    let alias_exact = pkg.aliases.iter().any(|a| normalize_text(a) == q);
    let alias_prefix = pkg
        .aliases
        .iter()
        .map(|a| score_text_match(query, a))
        .fold(0.0_f64, f64::max);

    let id_score = score_text_match(query, pkg.id.as_str());
    let name_score = score_text_match(query, &pkg.name);
    let tag_score = pkg
        .tags
        .iter()
        .map(|t| score_text_match(query, t))
        .fold(0.0_f64, f64::max);
    let desc_score = score_text_match(query, &pkg.description) * 0.85;
    let category_score = score_text_match(query, pkg.category.label()) * 0.8;

    let mut best = id_score
        .max(name_score)
        .max(alias_prefix * 0.98)
        .max(tag_score * 0.8)
        .max(desc_score)
        .max(category_score);

    if alias_exact {
        best = best.max(0.95);
        return Some((best, MatchTier::Alias));
    }

    // A multi-word query where all tokens match somewhere in the package text.
    let q_tokens: Vec<&str> = q.split_whitespace().collect();
    if q_tokens.len() > 1 {
        let haystack = format!(
            "{} {} {} {} {}",
            pkg.id,
            pkg.name,
            pkg.aliases.join(" "),
            pkg.tags.join(" "),
            pkg.description
        );
        let all_tokens = q_tokens
            .iter()
            .all(|t| score_text_match(t, &haystack) >= 0.7);
        if all_tokens {
            best = best.max(0.8);
        }
    }

    if best < 0.3 {
        return None;
    }
    let tier = if best >= 0.95 {
        MatchTier::Alias
    } else if best >= 0.6 {
        MatchTier::Fuzzy
    } else {
        MatchTier::Partial
    };
    Some((best.round_tier(), tier))
}

trait RoundTier {
    fn round_tier(self) -> f64;
}

impl RoundTier for f64 {
    fn round_tier(self) -> f64 {
        // Keep three decimals to avoid noisy UI values and unstable ordering.
        (self * 1000.0).round() / 1000.0
    }
}

fn build_result(
    pkg: &PackageDefinition,
    score: f64,
    tier: MatchTier,
    os: OsFamily,
    arch: Architecture,
) -> DiscoveryResult {
    let source_type = SourceType::Catalogue;
    let mut sources = vec![SourceRef {
        source_type,
        url: pkg.homepage.clone(),
        last_updated: None,
    }];
    let mut seen_types: HashSet<SourceType> = HashSet::from([source_type]);

    let mut versions = Vec::new();
    for v in &pkg.versions {
        if pkg.installation_method == InstallationMethod::WinGet {
            // WinGet resolves the newest version at install time; the catalogue
            // version is informational.
            versions.push(VersionInfo {
                version: v.version.clone(),
                is_default: v.is_default,
                source: source_type,
                download_url: None,
                size_bytes: v.size_bytes,
                release_date: v.release_date.clone(),
            });
            continue;
        }
        if let Some((url, _checksum, size)) = v.resolve_download(os, arch) {
            versions.push(VersionInfo {
                version: v.version.clone(),
                is_default: v.is_default,
                source: source_type,
                download_url: Some(url),
                size_bytes: size.or(v.size_bytes),
                release_date: v.release_date.clone(),
            });
        }
    }
    // Keep versions ordered ascending for consistent display.
    versions.sort_by(|a, b| compare_versions(&a.version, &b.version));

    if pkg.installation_method == InstallationMethod::WinGet
        && seen_types.insert(SourceType::WinGet)
    {
        sources.push(SourceRef {
            source_type: SourceType::WinGet,
            url: pkg
                .winget_id
                .as_ref()
                .map(|id| format!("https://winget.run/pkg/{id}")),
            last_updated: None,
        });
    }

    DiscoveryResult {
        package: pkg.clone(),
        score,
        match_tier: tier,
        sources,
        versions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::DependencyDefinition;

    fn service() -> DiscoveryService {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        DiscoveryService::with_platform(registry, OsFamily::Windows, Architecture::X64)
    }

    #[test]
    fn exact_and_alias_matches_rank_first() {
        let svc = service();
        let res = svc.search("ripgrep").unwrap();
        assert_eq!(res.results[0].package.id.as_str(), "ripgrep");
        assert_eq!(res.results[0].match_tier, MatchTier::Exact);
        assert_eq!(res.results[0].score, 1.0);

        let res = svc.search("rg").unwrap();
        assert_eq!(res.results[0].package.id.as_str(), "ripgrep");
        assert!(matches!(
            res.results[0].match_tier,
            MatchTier::Alias | MatchTier::Exact
        ));
    }

    #[test]
    fn fuzzy_and_description_search() {
        let svc = service();
        let res = svc.search("node").unwrap();
        assert_eq!(res.results[0].package.id.as_str(), "nodejs");
        let res = svc.search("python").unwrap();
        assert!(res
            .results
            .iter()
            .any(|r| r.package.id.as_str() == "python"));
        let res = svc.search("linter").unwrap();
        assert!(res.results.iter().any(|r| r.package.id.as_str() == "ruff"));
        let res = svc.search("zzzzzzdoesnotexist").unwrap();
        assert!(res.results.is_empty());
    }

    #[test]
    fn empty_query_lists_compatible_packages() {
        let svc = service();
        let res = svc.search("  ").unwrap();
        assert_eq!(res.total, res.results.len());
        assert!(res.total >= 15);
        assert!(res.results.iter().all(|r| r
            .package
            .supports_platform(OsFamily::Windows, Architecture::X64)));
    }

    #[test]
    fn non_windows_filters_winget_only_packages() {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let svc = DiscoveryService::with_platform(registry, OsFamily::Linux, Architecture::X64);
        let res = svc.search("").unwrap();
        assert!(res
            .results
            .iter()
            .all(|r| r.package.id.as_str() != "python"));
        assert!(res
            .results
            .iter()
            .any(|r| r.package.id.as_str() == "nodejs"));
        // Node.js on Linux resolves its unix asset.
        let node = svc.search("nodejs").unwrap();
        let node = node
            .results
            .iter()
            .find(|r| r.package.id.as_str() == "nodejs")
            .unwrap();
        assert!(node.versions.iter().all(|v| v
            .download_url
            .as_deref()
            .unwrap()
            .contains("linux-x64")));
    }

    #[test]
    fn cache_marks_repeated_queries() {
        let svc = service();
        let first = svc.search("git").unwrap();
        assert!(!first.cached);
        let second = svc.search("git").unwrap();
        assert!(second.cached);
        assert_eq!(first.total, second.total);
        svc.clear_cache();
        assert!(!svc.search("git").unwrap().cached);
    }

    #[test]
    fn refresh_reloads_and_clears_cache() {
        let svc = service();
        let _ = svc.search("git").unwrap();
        let refresh = svc.refresh().unwrap();
        assert!(refresh.packages_loaded >= 15);
        assert!(refresh.profiles_loaded >= 7);
        assert!(!svc.search("git").unwrap().cached);
    }

    #[test]
    fn category_filter_and_aliases() {
        let svc = service();
        let res = svc
            .search_filtered("", Some(PackageCategory::Runtime))
            .unwrap();
        assert!(res
            .results
            .iter()
            .all(|r| r.package.category == PackageCategory::Runtime));
        assert!(res
            .results
            .iter()
            .any(|r| r.package.id.as_str() == "nodejs"));
        assert_eq!(svc.get_package("rg").unwrap().id.as_str(), "ripgrep");
        assert_eq!(svc.get_package("node").unwrap().id.as_str(), "nodejs");
        assert!(svc.get_package("nope").is_none());
    }

    #[test]
    fn identity_texts_cover_all_packages() {
        let svc = service();
        let ids = svc.identity_texts();
        assert!(ids
            .iter()
            .any(|(id, text)| id == "nodejs" && text.contains("node")));
    }

    #[test]
    fn score_depends_on_query_shape() {
        let pkg = PackageDefinition {
            id: crate::types::PackageId::new("demo").unwrap(),
            name: "Demo Tool".into(),
            description: "A demo tool for testing".into(),
            category: PackageCategory::Utility,
            icon: None,
            homepage: None,
            license: None,
            versions: vec![],
            dependencies: vec![DependencyDefinition {
                package_id: crate::types::PackageId::new("git").unwrap(),
                kind: crate::types::DependencyKind::Required,
                version_constraint: None,
                reason: None,
            }],
            detection: Default::default(),
            environment: None,
            verification: Default::default(),
            installation_method: InstallationMethod::Archive,
            tags: vec!["testing".into()],
            platforms: vec![OsFamily::Windows],
            architectures: vec![Architecture::X64],
            requires_admin: false,
            requires_restart: false,
            winget_id: None,
            installer_args: vec![],
            aliases: vec!["dm".into()],
            bundled: false,
        };
        assert_eq!(score_package("demo", &pkg).unwrap().1, MatchTier::Exact);
        assert_eq!(score_package("dm", &pkg).unwrap().1, MatchTier::Alias);
        assert!(score_package("demo tool", &pkg).unwrap().0 >= 0.95);
        assert!(score_package("testing tool", &pkg).is_some());
        assert!(score_package("qqqqq", &pkg).is_none());
    }
}
