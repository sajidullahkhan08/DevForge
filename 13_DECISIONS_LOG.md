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

---

## ADR-011: Modernize Dependency Versions and Toolchain Choices

**Date**: 2026-12-25
**Status**: Accepted
**Deciders**: AI Agent (OpenCode), User

### Context
The dependency versions listed in `04_TECH_STACK.md` (rusqlite 0.31, reqwest 0.12, windows 0.58, zip 0.6, dirs 5, Vite 5, Tailwind 3, etc.) are stale for the current (late 2026) ecosystem, and some listed platform crates (`macos-sys 0.3`, `linux-sys 0.1`, `dbus 0.9`) are unnecessary or unmaintained. The original Electron project referenced throughout the docs is also not present locally (`../` has no `shared/` or `packages/`), so the registry catalogue is authored from scratch. Tauri CLI is not installed globally, and the original Tauri config README relies on global `cargo tauri`.

### Decision
- Resolve latest compatible stable versions at implementation time and commit lockfiles: Tauri 2.13, React 19.3, Vite 8, TypeScript 5.9, Tailwind CSS 4 (via `@tailwindcss/vite`), Zustand 5, TanStack Query 5, rusqlite 0.44 (`bundled`), reqwest 0.13 (`rustls`, no OpenSSL), zip 9 (deflate only; replaces redundant miniz_oxide + zip), windows 0.101, dirs 7, which 8, thiserror 2.
- Use `@tauri-apps/cli` as an npm dev dependency; no global Tauri CLI required.
- Drop Radix UI / Recharts in favour of lightweight Tailwind-based components and lucide-react icons to keep the bundle small; drop Tauri FS/HTTP/shell plugins since all OS access goes through Rust.
- Use `std`/`dirs`/profile-file logic for macOS and Linux environment management instead of exotic `*-sys` crates.
- Author a curated starter catalogue with real archive URLs and SHA-256 checksums (verified against upstream release metadata) plus WinGet definitions for Windows.
- Archive installs are implemented and verified before WinGet; WinGet is invoked via the `winget` CLI (with graceful "not available" handling) because no public WinGet REST API exists; a COM API implementation may replace it later.
- `verification_runs.package_id` is stored without a broken foreign key (installations.package_id is not unique); indexes are used instead.

### Consequences
**Positive**: Modern, maintained crates; no OpenSSL or C toolchain requirements beyond MSVC; faster and leaner frontend; reproducible builds via lockfiles; project is self-contained without the original source.

**Negative**: Newer major versions (zip 9, reqwest 0.13, Tailwind 4) have API differences from the docs, so module specs must be updated where they diverge. The `rustls` feature pulls `aws-lc-rs` (needs CMake/NASM on Windows build machines).

### Alternatives Considered
1. **Keep documented pin versions** - rejected: old APIs, security patches missing, some crates unmaintained.
2. **Radix UI + Recharts as documented** - rejected: extra bundle weight for little benefit in this UI.
3. **Separate WinGet REST API client** - rejected: no stable public REST API; CLI + COM fallback path documented.

---

## ADR-012: Command Facade, Event Bridge and Frontend Architecture

**Date**: 2026-12-25
**Status**: Accepted
**Deciders**: AI Agent (OpenCode)

### Context
Phase 6 needed a clean boundary between Tauri's thin command wrappers and the service layer, a way to push live queue progress to the UI without tight polling, and a frontend structure that stays close to the documented design while remaining lightweight (no Radix).

### Decision
- Put all business orchestration in `AppContext` (`context.rs`) and keep `commands.rs` as thin `#[tauri::command]` wrappers; blocking work runs on `tokio::task::spawn_blocking`. Errors cross the bridge as a serialized `CommandError { kind, message }`.
- Emit `QueueEvent`s from the backend as Tauri events named `queue:event`; the frontend `QueueEventBridge` updates the React Query cache and Zustand progress store, with a 5-second snapshot poll kept as a safety net (events are best-effort).
- Keep `InstallEngineOptions` mutable behind an `RwLock` so settings changes apply to new installs without restarting the app or rebuilding the engine. Proxy settings remain fixed at startup (documented in Settings UI).
- Use hash-based routing (`HashRouter`) for the desktop bundle, custom Tailwind CSS 4 primitives (CSS variables mapped through `@theme inline`) instead of Radix, and a single `PlanDialog` driven by the Zustand store for every "review before install" flow (discover, profiles, updates).
- Treat Profiles as a first-class workflow page; Projects ships as a placeholder until Phase 7; version updates are reviewed from Dashboard/Installed instead of a separate Version Manager page.

### Consequences
**Positive**: Service layer stays testable without Tauri; command layer is trivial to audit; the UI reacts to queue progress in real time; theme variables give consistent light/dark styling with a small CSS payload; shared plan dialog keeps install UX consistent.

**Negative**: Two paths for queue state (events + polling) need care to keep cache invalidation consistent. The frontend must mirror Rust's camelCase JSON shapes manually (`src/lib/types.ts`), which requires discipline when backend types change.

### Alternatives Considered
1. **Tauri commands calling services directly** - rejected: duplicates orchestration and makes commands hard to test.
2. **Polling only** - rejected: progress bars would feel laggy at 5-second intervals.
3. **Radix UI primitives** - rejected in ADR-011; custom primitives cover the needed dialog/tabs/switch behaviour with accessible roles and keyboard handling.

---

## ADR-013: Project Store, Activation Scripts and Folder Scanning

**Date**: 2026-12-25
**Status**: Accepted
**Deciders**: AI Agent (OpenCode)

### Context
Phase 7 needed per-project version pinning, `.devforge/activate.ps1` / `.devforge/activate.sh` generation, and project folder scanning. The spec proposed a `ProjectService` holding `Arc<AppContext>` (circular with the context owning services) and scripts that only listed pinned package names. Pins can reference both archive packages (which live in versioned directories under the managed install root) and WinGet/system installers (which do not), so script generation has to handle both cases and tell the user when a pin cannot produce a PATH entry.

### Decision
- Store projects in `<data_dir>/projects.json` rather than SQLite: project records carry a nested `packageId -> version` map and small counts, so a JSON store avoids a migration and join table. Writes are atomic (`projects.json.tmp` then rename); corrupt files are backed up as `projects.json.bak` and replaced with an empty list, matching `ConfigService` behaviour. `ProjectConfig` gains a UUID `id` so projects can be renamed without changing identity; `pinned_versions` is a `BTreeMap` for deterministic output.
- `ProjectService` is constructed with `Arc<RegistryService>` and `Arc<Database>` (not `AppContext`), and `AppContext` exposes the command-facing project operations plus activity logging.
- Project paths are canonicalised (stripping the Windows verbatim prefix) and duplicate paths are rejected. Pinning validates the package id and that the version exists in the catalogue; re-pinning switches versions. `plan_requests` feeds pinned versions into the existing planner, so the UI reuses `PlanDialog` for "Install pinned".
- Generate both scripts for every project. PATH entries are derived from each package's environment path templates with `{install_dir}` expanded: for archive packages the directory is the active installation's directory when it matches the pinned version, otherwise `<install_root>/<package_id>/<version>`; if the directory does not exist yet the script warns at runtime and the preview reports a warning. Non-archive pins (WinGet/OfficialInstaller) only produce PATH entries when the active installation matches the pinned version, otherwise they are skipped with an explicit warning. Unix entries use forward slashes; PowerShell single-quote and Bash single-quote escaping are applied; variable names are validated. Scripts only modify the current session's `PATH`/variables and never write global state.
- Previewing activation is side-effect free; generating writes `<project>/.devforge/activate.ps1` and `activate.sh` (executable bit on Unix) and records an activity. Removing a project deletes only the record, leaving generated scripts in place.
- Scanning checks explicit version files first (`.nvmrc`, `.node-version`, `.python-version`, `rust-toolchain(.toml)`, `.tool-versions`), then manifest hints (`go.mod`, `pyproject.toml`, and presence of `package.json`, `deno.json(c)`, `bun.lock(b)`, `requirements.txt`/`setup.py`, `Cargo.toml`, `build.zig`, `Dockerfile`, `uv.lock`). Requested versions resolve exactly or by highest matching prefix in the catalogue; unmatched requests fall back to the latest catalogue version with a note. Suggestions are applied by the UI via create followed by sequential pin calls so partial pin failures can be reported without losing the created project.

### Consequences
**Positive**: No schema migration; project files are human-readable and portable; script generation explains rather than silently drops pins that cannot map to a versioned directory; the UI stays consistent by reusing the shared plan dialog; scanning is useful without locking users into a particular toolchain manager.

**Negative**: Projects live outside SQLite, so backup/restore and cross-references are separate from the database; add-project pinning is not transactional (failed pins are reported in a warning toast after creation); Windows paths containing single quotes are escaped for PowerShell/Bash but unusual path characters remain the user's responsibility.

### Alternatives Considered
1. **SQLite `projects` + `project_pins` tables** - rejected for now: extra migration and CRUD for small, nested data with no query needs.
2. **`ProjectService` holding `Arc<AppContext>`** - rejected: circular ownership and harder unit tests; narrow dependencies keep the service testable.
3. **Embedding pinned versions in shell-specific `.env` files only** - rejected by the spec; explicit activation scripts are clearer and auditable.
4. **Auto-generating scripts on every pin change** - rejected: writing to the user's repository should be explicit; the UI previews and requires "Generate scripts".