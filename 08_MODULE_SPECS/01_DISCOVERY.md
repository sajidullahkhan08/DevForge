# Module Spec: Discovery

## Overview

The Discovery module handles searching, ranking, deduplicating, and resolving versions of development tools from multiple sources (curated catalogue, WinGet, vendor feeds).

## Requirements

### FR-DIS-001: Identity-Aware Search
- Search by canonical identity, not just name
- Normalize software text for matching
- Fuzzy matching with scoring
- Merge results from multiple sources

### FR-DIS-002: Ranking and Deduplication
- Rank by relevance score
- Deduplicate by canonical identity
- Preserve source provenance
- Cache search results

### FR-DIS-003: Version Resolution
- Resolve versions from multiple sources
- Compare using semantic versioning
- Identify newest version
- Track version provenance

### FR-DIS-004: Compatibility Checking
- Check architecture compatibility
- Check OS compatibility
- Filter incompatible packages
- Warn about issues

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryResult {
    pub package: PackageDefinition,
    pub score: f64,
    pub match_tier: MatchTier,
    pub sources: Vec<SourceRef>,
    pub versions: Vec<VersionInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchTier {
    Exact,
    Alias,
    Fuzzy,
    Partial,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceRef {
    pub source_type: SourceType,
    pub url: Option<String>,
    pub last_updated: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceType {
    Catalogue,
    WinGet,
    VendorFeed,
    Official,
}
```

### Service

```rust
pub struct DiscoveryService {
    ctx: Arc<AppContext>,
    cache: RwLock<DiscoveryCache>,
}

impl DiscoveryService {
    pub async fn search(&self, query: &str) -> Result<SearchResponse>;
    pub async fn refresh(&self) -> Result<RefreshResult>;
    pub async fn get_package(&self, id: &str) -> Result<Option<PackageDefinition>>;
}
```

### Identity Matching

```rust
pub fn match_identities(text: &str) -> Vec<CanonicalIdentity> {
    // Normalize text
    // Match against known identities
    // Return matched identities with scores
}

pub fn score_text_match(query: &str, target: &str) -> f64 {
    // Fuzzy matching score
    // Exact match = 1.0
    // Partial match = 0.5-0.9
    // No match = 0.0
}
```

## Implementation Notes

### Original Reference
- `../shared/identity.ts` - Canonical identities and matching
- `../shared/discovery.ts` - Search, ranking, dedupe
- `../electron/main/services/discovery/DiscoveryService.ts` - Service implementation

### Key Improvements
1. Use `semver` crate instead of custom version comparison
2. Use direct HTTP instead of PowerShell for vendor feeds
3. Simpler caching (in-memory + file)
4. Trait-based identity matching

### Cross-Platform Considerations
- Identity matching is platform-agnostic
- Version resolution is platform-agnostic
- Only source availability differs by platform

## Status

- [x] Types defined
- [x] Service implemented
- [x] Caching implemented
- [x] Tauri commands
- [x] Frontend integration
- [x] Tests written

### Implementation Notes (2026-12-25)
- Implemented in `src-tauri/src/services/discovery.rs`. Search covers the curated registry; WinGet-CLI enrichment is merged at the command layer where available. Cache is in-memory (64 entries), keyed by normalized query + category, and cleared on refresh. Incompatible packages (not installable on the current OS/arch) are filtered out; all search results are version-resolved for the current platform.
- Phase 6: `discovery_search`, `discovery_refresh` and `discovery_get_package` commands via `AppContext`; the Discover page exposes search, category filter (`/` shortcut), catalogue refresh and package details.