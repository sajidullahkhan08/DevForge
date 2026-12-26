# 05. Design Decisions

## 5.1 Architecture Decisions

### DD-001: Single Process vs Multi-Process

**Decision**: Single process with Tauri WebView

**Rationale**:
- Eliminates IPC overhead (JSON serialization/deserialization)
- Eliminates process management complexity
- Rust type safety replaces runtime validation
- Better performance (no context switching)
- Simpler debugging (single process)

**Trade-offs**:
- Less isolation between frontend and backend
- Frontend crash can crash entire app
- Mitigation: Use Tauri's crash handling, WebView isolation

### DD-002: Tauri vs Electron

**Decision**: Tauri 2.x

**Rationale**:
- 10-20x smaller binary size
- 3-4x lower memory footprint
- Native WebView (no bundled Chromium)
- Rust backend (type safety, performance)
- Cross-platform by default
- Active development, growing ecosystem

**Trade-offs**:
- Smaller ecosystem than Electron
- WebView differences across platforms
- Less mature tooling
- Mitigation: Use well-tested crates, fallback strategies

### DD-003: Trait-Based Services vs Concrete Classes

**Decision**: Trait-based service layer with context injection

**Rationale**:
- Compile-time polymorphism where possible
- Runtime polymorphism for platform abstraction
- Testable (mock traits in tests)
- Clean dependency injection
- Follows Rust idioms

**Trade-offs**:
- Slightly more boilerplate
- Dynamic dispatch overhead (minimal)
- Mitigation: Use generics where performance critical

### DD-004: SQLite vs JSON for State

**Decision**: SQLite for relational data, JSON for config

**Rationale**:
- SQLite: ACID transactions, relational queries, proven
- JSON: Human-readable, simple, no migration needed
- Clear separation of concerns
- SQLite bundled (no system dependency)

**Trade-offs**:
- Two storage systems to maintain
- SQLite adds binary size (~1MB)
- Mitigation: Abstract storage behind traits

### DD-005: Direct OS APIs vs Shell Scripts

**Decision**: Direct OS APIs (Win32, Cocoa, D-Bus)

**Rationale**:
- No shell injection risks
- No string parsing of command output
- Better performance (no process spawning)
- Type-safe returns
- Cross-platform abstraction

**Trade-offs**:
- More code for each platform
- Platform-specific bugs
- Mitigation: Comprehensive testing per platform

### DD-006: Async vs Sync

**Decision**: Async everywhere (Tokio)

**Rationale**:
- Non-blocking I/O (downloads, DB, HTTP)
- Better concurrency (parallel detection, verification)
- Tokio is industry standard
- Tauri supports async commands natively

**Trade-offs**:
- Async complexity (lifetimes, Send bounds)
- Debugging async code is harder
- Mitigation: Use tracing, structured logging

### DD-007: Error Handling Strategy

**Decision**: Custom error enum with thiserror + anyhow

**Rationale**:
- Type-safe errors (thiserror for library)
- Easy propagation (anyhow for app code)
- Clear error messages
- Serializable for frontend (to_string)

**Trade-offs**:
- Need to define error variants
- Frontend gets string errors only
- Mitigation: Rich error types with context

### DD-008: Version Comparison

**Decision**: Use `semver` crate

**Rationale**:
- Standard semver parsing
- Handles pre-release, build metadata
- Well-tested, widely used
- Replaces custom TS comparison logic

**Trade-offs**:
- Some packages don't follow semver
- Need fallback for non-semver versions
- Mitigation: Custom comparison for edge cases

### DD-009: ZIP Extraction

**Decision**: Use `miniz_oxide` + `zip` crate

**Rationale**:
- Pure Rust (no C dependencies)
- Memory safe (no buffer overflows)
- Well-audited
- Supports streaming extraction

**Trade-offs**:
- Slightly larger than yauzl
- Need to implement safety checks
- Mitigation: Comprehensive extraction tests

### DD-010: HTTP Client

**Decision**: Use `reqwest` with rustls

**Rationale**:
- Most popular Rust HTTP client
- Async support
- Streaming downloads
- rustls (pure Rust TLS, no OpenSSL dependency)

**Trade-offs**:
- Large dependency tree
- Compile time impact
- Mitigation: Feature flags to reduce size

## 5.2 Data Flow

### Installation Flow

```
User Request
    ↓
Tauri Command (install_plan)
    ↓
Planner Service
    ├── Resolve dependencies
    ├── Check already installed
    ├── Topological sort
    └── Generate plan
    ↓
Return plan to frontend
    ↓
User confirms
    ↓
Tauri Command (install_execute)
    ↓
Queue Service
    ├── Add to queue
    └── Start processing
    ↓
For each step:
    ├── Download Service (if needed)
    ├── Install Service (extract/run installer)
    ├── Environment Service (configure)
    └── Verification Service (verify)
    ↓
Update database
    ↓
Notify frontend (progress events)
    ↓
Complete
```

### Detection Flow

```
Detection Request
    ↓
Detection Service
    ├── Check database cache (fast)
    ├── Check Windows Registry (Win32 API)
    ├── Check WinGet (REST API)
    ├── Probe command output
    └── Check file presence
    ↓
Aggregate results
    ↓
Return highest confidence detection
    ↓
Update cache
```

## 5.3 Module Boundaries

### Clear Separation

1. **Commands Layer**: Tauri command handlers (thin, delegate to services)
2. **Services Layer**: Business logic (discovery, install, detection, etc.)
3. **Platform Layer**: OS-specific implementations
4. **Storage Layer**: Database, config, cache
5. **Types Layer**: Shared types (no logic)

### Dependency Rules

- Commands → Services (allowed)
- Services → Platform (allowed)
- Services → Storage (allowed)
- Services → Types (allowed)
- Platform → Storage (NOT allowed)
- Storage → Services (NOT allowed)
- Types → anything (NOT allowed)

## 5.4 Testing Strategy

### Unit Tests
- Test each service in isolation
- Mock platform and storage traits
- Use `mockall` for trait mocking
- Target: > 80% coverage

### Integration Tests
- Test service interactions
- Use temporary databases
- Test real file system operations
- Test HTTP with mock server

### E2E Tests
- Test full user flows
- Use Tauri's testing framework
- Test on all platforms

## 5.5 Naming Conventions

### Rust
- **Modules**: snake_case (`discovery_service`)
- **Structs**: PascalCase (`DiscoveryService`)
- **Traits**: PascalCase (`Platform`, `Service`)
- **Functions**: snake_case (`search_packages`)
- **Constants**: SCREAMING_SNAKE_CASE (`MAX_CONCURRENT_DOWNLOADS`)
- **Enums**: PascalCase (`InstallState`)

### TypeScript
- **Files**: camelCase or kebab-case
- **Components**: PascalCase (`PackageCard`)
- **Functions**: camelCase (`searchPackages`)
- **Constants**: SCREAMING_SNAKE_CASE
- **Interfaces**: PascalCase (`PackageDefinition`)

## 5.6 Code Organization

### Rust Module Structure

```rust
// services/discovery/mod.rs
pub mod service;
pub mod types;
pub mod ranking;
pub mod cache;

pub use service::DiscoveryService;
pub use types::*;

// services/discovery/service.rs
pub struct DiscoveryService {
    ctx: Arc<AppContext>,
}

impl DiscoveryService {
    pub fn new(ctx: Arc<AppContext>) -> Self { ... }
    pub async fn search(&self, query: &str) -> Result<SearchResponse> { ... }
    pub async fn refresh(&self) -> Result<RefreshResult> { ... }
}
```

### TypeScript Module Structure

```typescript
// lib/tauri.ts
export const commands = {
    discovery: {
        search: (query: string) => invoke('discovery_search', { query }),
        refresh: () => invoke('discovery_refresh'),
    },
    install: {
        plan: (requests: InstallRequest[]) => invoke('install_plan', { requests }),
        execute: (planId: string) => invoke('install_execute', { planId }),
    },
};
```

## 5.7 Configuration Management

### Config File Location
- **Windows**: `%APPDATA%\DevForgeRust\config.json`
- **macOS**: `~/Library/Application Support/DevForgeRust/config.json`
- **Linux**: `~/.local/share/DevForgeRust/config.json`

The `DevForgeRust` folder is deliberately distinct from the legacy Electron app's `%APPDATA%\devforge`
(same path on case-insensitive Windows) so the two apps never share config or database files.

### Config Structure

```json
{
  "theme": "system",
  "startupPage": "dashboard",
  "installDir": "C:\\DevForge",
  "installScope": "user",
  "defaultMethod": "auto",
  "downloadDir": "C:\\DevForge\\downloads",
  "concurrentDownloads": 3,
  "autoVerify": true,
  "confirmInstall": true,
  "envScope": "user",
  "pathStrategy": "append",
  "backupBeforeChange": true,
  "notifyOnComplete": true,
  "notifyOnFailure": true,
  "notifyOnUpdates": true,
  "checkUpstreamUpdates": true,
  "proxyUrl": ""
}
```

### Config Validation
- Use serde with `#[serde(default)]` for missing fields
- Validate on load, use defaults for invalid values
- Never crash on config errors

## 5.8 Logging Strategy

### Log Levels
- **ERROR**: Failures that affect functionality
- **WARN**: Potential issues, degraded performance
- **INFO**: Normal operations, state changes
- **DEBUG**: Detailed flow, variable values
- **TRACE**: Very detailed, per-function

### Log Output
- **File**: Rolling log files in app data dir
- **Console**: In dev mode only
- **Structured**: JSON format for parsing

### Log Rotation
- Max 10 MB per file
- Keep 5 files
- Compress old files

## 5.9 Caching Strategy

### Cache Types

| Cache | TTL | Invalidation |
|---|---|---|
| Discovery search | 5 min | Manual refresh |
| Package metadata | 1 hour | Version change |
| Detection results | 10 min | Manual refresh |
| WinGet list | 30 min | Package change |
| Download files | Permanent | Manual clear |

### Cache Implementation

```rust
struct Cache<K, V> {
    entries: HashMap<K, CacheEntry<V>>,
    ttl: Duration,
}

struct CacheEntry<V> {
    value: V,
    created_at: Instant,
    expires_at: Instant,
}
```

## 5.10 Concurrency Model

### Thread Pools

1. **Main Thread**: Tauri event loop, UI updates
2. **Tokio Runtime**: Async tasks (downloads, HTTP, DB)
3. **Blocking Pool**: CPU-intensive tasks (ZIP extraction, checksums)

### Synchronization

- Use `Arc<Mutex<T>>` for shared mutable state
- Use `Arc<RwLock<T>>` for read-heavy data
- Use channels (`mpsc`) for communication
- Avoid global state where possible

### Deadlock Prevention

- Always acquire locks in consistent order
- Use `try_lock` with timeout
- Prefer message passing over shared state
- Keep lock scope minimal