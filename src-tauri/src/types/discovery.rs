//! Discovery domain types.

use serde::{Deserialize, Serialize};

use super::package::{PackageDefinition, RegistryVersion};

/// Quality of a search match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchTier {
    Exact,
    Alias,
    Fuzzy,
    Partial,
}

/// Where a package/version came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SourceType {
    #[default]
    Catalogue,
    WinGet,
    VendorFeed,
    Official,
}

/// Provenance reference for a discovery result.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    pub source_type: SourceType,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub last_updated: Option<chrono::DateTime<chrono::Utc>>,
}

/// Resolved version information shown in search results.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub version: String,
    pub is_default: bool,
    #[serde(default)]
    pub source: SourceType,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub release_date: Option<String>,
}

impl From<(&RegistryVersion, SourceType)> for VersionInfo {
    fn from((v, source): (&RegistryVersion, SourceType)) -> Self {
        Self {
            version: v.version.clone(),
            is_default: v.is_default,
            source,
            download_url: v.download_url.clone(),
            size_bytes: v.size_bytes,
            release_date: v.release_date.clone(),
        }
    }
}

/// A ranked discovery result.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryResult {
    pub package: PackageDefinition,
    pub score: f64,
    pub match_tier: MatchTier,
    pub sources: Vec<SourceRef>,
    pub versions: Vec<VersionInfo>,
}

/// Response of `discovery_search`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub query: String,
    pub results: Vec<DiscoveryResult>,
    pub total: usize,
    pub took_ms: u64,
    pub cached: bool,
}

/// Result of reloading the catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshResult {
    pub packages_loaded: usize,
    pub profiles_loaded: usize,
    pub duration_ms: u64,
}

/// Identity match candidate (identity id + score).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityMatch {
    pub id: String,
    pub score: f64,
}
