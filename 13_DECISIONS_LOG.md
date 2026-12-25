# 13. Architecture Decision Records (ADRs)

## ADR-001: Use Tauri Instead of Electron

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
The original DevForge uses Electron, which has 200+ MB memory footprint, 2-3s launch time, and 150+ MB binary size. We need to minimize resource usage.

### Decision
Use Tauri 2.x with native WebView instead of Electron.

### Consequences
**Positive**:
- 10-20x smaller binary size
- 3-4x lower memory footprint
- Native OS WebView (no bundled Chromium)
- Rust backend (type safety, performance)
- Cross-platform by default

**Negative**:
- Smaller ecosystem than Electron
- WebView differences across platforms
- Less mature tooling

### Alternatives Considered
1. **Electron** - Rejected due to resource usage
2. **Neutralino** - Rejected due to limited features
3. **Wails (Go)** - Rejected due to Go runtime overhead
4. **Custom WebView** - Rejected due to complexity

---

## ADR-002: Single Process Architecture

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Electron's multi-process architecture (main + preload + renderer) creates IPC overhead and complexity. Rust's type safety can replace runtime validation.

### Decision
Use single-process architecture with Tauri commands.

### Consequences
**Positive**:
- No IPC overhead (no JSON serialization)
- No process management complexity
- Rust type system replaces Zod validation
- Simpler debugging

**Negative**:
- Less isolation between frontend and backend
- Frontend crash can crash entire app

### Alternatives Considered
1. **Multi-process with IPC** - Rejected due to overhead
2. **Shared memory** - Rejected due to complexity

---

## ADR-003: Direct OS APIs Instead of Shell Scripts

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Original uses 20+ PowerShell scripts for registry, services, environment. These are fragile, slow, and Windows-only.

### Decision
Use direct OS APIs (Win32, Cocoa, D-Bus) via Rust crates.

### Consequences
**Positive**:
- No shell injection risks
- No string parsing of command output
- Better performance (no process spawning)
- Type-safe returns
- Cross-platform abstraction

**Negative**:
- More code for each platform
- Platform-specific bugs
- Need to learn OS APIs

### Alternatives Considered
1. **Keep PowerShell scripts** - Rejected due to fragility and Windows-only
2. **Use CLI tools** - Rejected due to performance and parsing
3. **Use REST APIs only** - Rejected (not available for all operations)

---

## ADR-004: SQLite for Relational Data Only

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Original uses SQLite for everything (config, installations, logs, activities). This adds overhead and complexity.

### Decision
Use SQLite only for relational data (installations, history). Use JSON for config, files for logs.

### Consequences
**Positive**:
- Simpler schema (4 tables vs 10+)
- No DB for simple config
- Faster startup (no DB init for config)
- Human-readable config

**Negative**:
- Two storage systems to maintain
- Need to handle both in code

### Alternatives Considered
1. **SQLite for everything** - Rejected due to overhead
2. **JSON for everything** - Rejected (no relational queries)
3. **No database** - Rejected (need queryable history)

---

## ADR-005: Trait-Based Platform Abstraction

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Need to support Windows, macOS, and Linux with different OS APIs.

### Decision
Use Rust traits for platform abstraction with OS-specific implementations.

### Consequences
**Positive**:
- Clean abstraction
- Compile-time dispatch where possible
- Testable (mock traits)
- Clear boundaries

**Negative**:
- Dynamic dispatch overhead (minimal)
- Need to implement for each platform

### Alternatives Considered
1. **Conditional compilation only** - Rejected (hard to test)
2. **Runtime plugin system** - Rejected (overkill)

---

## ADR-006: Use semver Crate for Version Comparison

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Original has custom version comparison logic (50+ lines) that handles edge cases poorly.

### Decision
Use `semver` crate for standard semantic versioning.

### Consequences
**Positive**:
- Standard parsing and comparison
- Well-tested, widely used
- Handles pre-release, build metadata
- Less code to maintain

**Negative**:
- Some packages don't follow semver
- Need fallback for non-semver versions

### Alternatives Considered
1. **Custom comparison** - Rejected (reinventing wheel)
2. **version-compare crate** - Rejected (less popular)

---

## ADR-007: Use miniz_oxide for ZIP Extraction

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Original uses `yauzl` which has had security vulnerabilities. Need safe ZIP extraction.

### Decision
Use `miniz_oxide` (pure Rust, memory safe) for ZIP extraction.

### Consequences
**Positive**:
- Pure Rust (no C dependencies)
- Memory safe (no buffer overflows)
- Well-audited
- Supports streaming

**Negative**:
- Slightly larger than yauzl
- Need to implement safety checks

### Alternatives Considered
1. **yauzl** - Rejected (security vulnerabilities)
2. **zip crate** - Considered (may use alongside miniz_oxide)
3. **flate2** - Rejected (lower-level, need more code)

---

## ADR-008: Async Everywhere with Tokio

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Need concurrent operations (downloads, detection, verification) without blocking UI.

### Decision
Use Tokio async runtime for all I/O operations.

### Consequences
**Positive**:
- Non-blocking I/O
- Better concurrency
- Industry standard
- Tauri supports async commands

**Negative**:
- Async complexity (lifetimes, Send bounds)
- Debugging async code is harder

### Alternatives Considered
1. **Sync with threads** - Rejected (complex, error-prone)
2. **async-std** - Rejected (less popular than Tokio)

---

## ADR-009: Context Injection Over Constructor Injection

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Original services have 5+ constructor dependencies, making them hard to test and understand.

### Decision
Use single AppContext object injected into services.

### Consequences
**Positive**:
- Simpler constructors
- Easier testing (mock one context)
- Clear dependency graph
- Follows Rust idioms

**Negative**:
- Less explicit dependencies
- Context can grow large

### Alternatives Considered
1. **Constructor injection** - Rejected (too many params)
2. **Service locator** - Rejected (anti-pattern)

---

## ADR-010: Compile-Time Type Safety Over Runtime Validation

**Date**: 2025-01-01
**Status**: Accepted
**Deciders**: Project Team

### Context
Original uses Zod for runtime validation of all IPC payloads. This adds overhead and can fail at runtime.

### Decision
Use Rust's type system for compile-time safety. Validate at construction time only.

### Consequences
**Positive**:
- No runtime validation overhead
- Errors caught at compile time
- Cleaner command handlers
- Better developer experience

**Negative**:
- Need to design types carefully
- Validation logic in constructors

### Alternatives Considered
1. **Runtime validation (Zod-like)** - Rejected (overhead, runtime errors)
2. **No validation** - Rejected (unsafe)