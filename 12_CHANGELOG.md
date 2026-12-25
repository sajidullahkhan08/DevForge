# 12. Change Log

## [2026-12-25] - Phase 5: Installation Engine & Queue

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: Installation / Queue / Archive / Catalogue

### Changes
- Added archive extraction (`services/archive.rs`): zip and tar.gz, content-sniffed format detection (extension-less URLs work), zip-slip / tar traversal protection, symlink/hardlink/special-file rejection, size and entry-count limits (8 GiB / 200k), single-root-folder stripping, atomic staging-directory swap so failures never leave half-extracted tools.
- Added `InstallEngine` (`services/install.rs`): end-to-end pipeline producing `InstallProgressEvent`s — preparing → download (cached archive reuse when checksum + size match, SHA-256 verification via `DownloadService`) → extract → configure environment (PATH entries + variables, `{install_dir}` expansion) → verify (unless disabled; failed verification rolls back the extracted directory and records nothing as installed) → record installation/verification run/activity. Supports Archive, WinGet (CLI install with "already installed" handling, registry install-dir lookup), OfficialInstaller (exe/msi), Auto method selection, and uninstall (archive file + env cleanup with install-root containment guard, WinGet uninstall).
- Added serialized `QueueService` (`services/queue.rs`): persistent SQLite queue with a single Tokio worker, `QueueExecutor` trait (implemented by `InstallEngine`, fakeable in tests), pause/resume, cancel (pending immediately; running via `Arc<AtomicBool>` checked by the downloader and at stage boundaries), retry (single + all failed), remove, reorder pending items, clear finished, dedupe by package, plan enqueueing (skips `Skip` steps), broadcast `QueueEvent` progress/snapshot stream, startup reset of stuck running items, failure activity logging, terminal progress events.
- Updated catalogue updater (`scripts/update-archive-catalogue.mjs`): scrapes GitHub release pages (`/releases/latest` redirect + `/releases/expanded_assets/<tag>`) instead of the rate-limited REST API, producing direct `github.com/.../releases/download/...` URLs with real sha256 digests; fixed the Windows selector that matched `bun-darwin-x64.zip`. Regenerated `catalogue/archive.json` (11 archive packages, 4 platform assets each where available); verified a downloaded asset's SHA-256 against the catalogue.
- `DownloadService` now sends `Accept: application/octet-stream` for legacy `api.github.com/.../releases/assets/...` URLs.

### Files Created
- `src-tauri/src/services/{archive,install,queue}.rs`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` — 118 tests passed.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` — clean.
- End-to-end hash check: `fd` Windows archive downloaded from the regenerated direct URL matches the catalogue SHA-256.

---

## [2026-12-25] - Phase 4: Platform Layer, Detection, Verification & Environment

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: Platform / Detection / Verification / Environment

### Changes
- Added `platform` abstraction (`Platform` trait, `InMemoryPlatform` for tests, command-line splitting, PATH-merging, program resolution and timeout-aware command runner with console-window suppression on Windows).
- Added Windows implementation using Win32 APIs directly: Registry-based environment read/write/delete (`HKCU\Environment`, HKLM session environment), `WM_SETTINGCHANGE` broadcast, Registry key existence/string reads, SCM service existence, `IsUserAnAdmin`, OS version from `CurrentVersion`. No PowerShell.
- Added best-effort Unix implementation (managed `unix_env.json` store merged with process env, systemd unit path checks, `uname`/`os-release`).
- Added `DetectionService`: database → registry → command probe → file presence → service priority chain, multi-signal evidence, version extraction, confidence levels, TTL cache with invalidation, batch/all detection.
- Added `VerificationService`: parallel command/file/registry/service checks plus optional `winget list` check, expected-output matching, per-check timing/evidence, outcome aggregation, persistence of runs and update of active installation status.
- Added `EnvironmentService`: typed mutation simulation, non-destructive preview, apply with automatic per-change backup, best-effort rollback on write failure, revert, backup listing, PATH helpers and input validation.

### Files Created
- `src-tauri/src/platform/{mod,windows,unix}.rs`
- `src-tauri/src/services/{environment,detection,verification}.rs`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` — 89 tests passed.

---

## [2026-12-25] - Phase 3: Discovery & Installation Planning

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: Discovery / Planning

### Changes
- Added `DiscoveryService`: identity-aware ranked search over the registry (exact, alias, fuzzy, partial tiers), multi-signal scoring (id, name, aliases, tags, description, category, multi-token queries), platform-compatibility filtering, per-platform version resolution, optional category filter, in-memory LRU-style search cache, `refresh()` and alias lookup.
- Added `Planner`: request validation, transitive required-dependency resolution (optional deps skipped), circular dependency detection with readable cycle path, deterministic dependency-first ordering, installed-version-aware action selection (Install/Update/Reinstall/Skip), platform compatibility errors, size estimates from resolved assets, env/verification hints, admin/restart warnings, disk-space checks (Win32 `GetDiskFreeSpaceExW`) and `find_cycle` helper.

### Files Created
- `src-tauri/src/services/discovery.rs`
- `src-tauri/src/services/planner.rs`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` — 56 tests passed.

---

## [2026-12-25] - Phase 2: Storage, Config & Download Service

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: Storage / Download

### Changes
- Added SQLite `Database` (`storage/database.rs`) with bundled SQLite, WAL mode, `user_version` migrations, and CRUD for installations (with automatic active-version management), verification runs, activities (filter + search + pagination) and queue items (positions, state transitions, clearing, startup reset).
- Added `ConfigService` (`storage/config.rs`) that loads/sanitizes/patches/persists `config.json` atomically, creates defaults on first run, and backs up corrupt config files to `config.json.bak`.
- Added `DownloadService` (`services/download.rs`): HTTPS-only streaming downloads via reqwest, SHA-256 verification, size verification, `.part` temp file + atomic rename, progress callback (bytes/percent/speed/ETA), retry with backoff, cancellation flag, semaphore-limited concurrent download helper, proxy support, and `sha256_file` helper.

### Files Created
- `src-tauri/src/storage/{mod,database,config}.rs`
- `src-tauri/src/services/download.rs`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` — 37 tests passed.

---

## [2026-12-25] - Phase 1: Core Domain, Utilities & Registry Catalogue

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: Core types / Registry / Utilities

### Changes
- Added `AppError` error enum with categories and `Result<T>` alias.
- Added shared domain types for package/registry, discovery, installation/planning, detection, environment, verification, download, project, settings/config, queue, activity/dashboard, and profiles. `PackageId` is a validated newtype with custom serde deserialization; all payload structs use camelCase JSON.
- Added utilities: semver-aware version comparison with non-semver fallback, constraint matching, version extraction from command output; text normalization, fuzzy scoring and identity matching; PATH splitting/joining/dedupe/add/remove and `{install_dir}` template expansion.
- Implemented `RegistryService`: loads embedded catalogue (archive + winget + profiles), validates HTTPS URLs, SHA-256 checksums, WinGet ids, env names, dependency/profile references; indexes by id; queries/search; external package file loading.
- Authored curated starter catalogue of 19 packages:
  - 11 verified archive packages with real multi-platform assets and SHA-256 checksums: ripgrep, fd, bat, Starship, Deno, Bun, uv, Ruff, Zig, Go, Node.js.
  - 8 WinGet packages: Python 3.14, Git, VS Code, Temurin JDK 21, Rustup, Docker Desktop, PostgreSQL 17, PowerShell 7.
  - 9 built-in profiles (Python, Node.js, Web, MERN, Java, C/C++, Database, Systems/CLI, Essentials).
- Added `scripts/update-archive-catalogue.mjs` to regenerate archive package metadata/checksums from upstream release APIs.
- Fixed `PackageId` serde validation and `semver` build-metadata precedence handling discovered by tests.

### Files Created
- `src-tauri/src/error.rs`
- `src-tauri/src/types/*.rs` (14 files)
- `src-tauri/src/utils/{mod,version,text,path}.rs`
- `src-tauri/src/services/{mod,registry}.rs`
- `src-tauri/catalogue/{archive,winget,profiles}.json`
- `scripts/update-archive-catalogue.mjs`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` — 22 tests passed.

---

## [2026-12-25] - Phase 0: Project Scaffold & Tooling

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: All / UI Renderer

### Changes
- Scaffolded Tauri 2 + React 19 + TypeScript + Vite 8 + Tailwind CSS 4 project.
- Added Tauri configuration (1280x840 window, CSP, NSIS bundle target), capabilities and generated app icons.
- Configured Cargo profiles and pinned current (2026) dependency versions: tauri 2.13, rusqlite 0.44 (bundled), reqwest 0.13 (rustls), zip 9, windows 0.101, dirs 7, which 8, thiserror 2, tokio 1.
- Added `app_info` health-check Tauri command with a unit test and a minimal connecting frontend screen.
- Added GitHub Actions CI workflow (fmt, clippy, test on Windows/Linux; frontend build + tests).
- Tauri CLI is used through the npm dev dependency `@tauri-apps/cli` instead of a global `cargo install tauri-cli`.

### Files Created
- `package.json`, `package-lock.json`, `vite.config.ts`, `tsconfig.json`, `tsconfig.node.json`, `index.html`, `.gitignore`
- `src/index.css`, `src/main.tsx`, `src/App.tsx`, `src/vite-env.d.ts`, `src/test/setup.ts`
- `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/icons/*`
- `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`
- `.github/workflows/ci.yml`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` — 1 test passed.
- `npm run build` — type-check and Vite production build succeeded.

---

## [2025-01-01] - Project Initialization

**Author**: AI Agent (Initial Setup)
**Type**: Docs
**Module**: All

### Changes
- Created project directory structure
- Created all context .md files
- Documented problem statement, SRS, architecture, tech stack
- Documented design decisions, improvements, roadmap
- Created module specifications for all 11 modules
- Created testing strategy, build/deploy guide
- Created context update loop protocol
- Created glossary and AI agent guide

### Files Created
- `README.md` - Project overview
- `PROJECT_CONTEXT.md` - Master context
- `01_PROBLEM_STATEMENT.md` - Problem statement
- `02_SRS.md` - Software requirements
- `03_ARCHITECTURE.md` - Architecture
- `04_TECH_STACK.md` - Technology stack
- `05_DESIGN_DECISIONS.md` - Design decisions
- `06_IMPROVEMENTS.md` - Weaknesses and improvements
- `07_ROADMAP.md` - Implementation roadmap
- `08_MODULE_SPECS/*.md` - Module specifications
- `09_TESTING_STRATEGY.md` - Testing strategy
- `10_BUILD_DEPLOY.md` - Build and deployment
- `11_CONTEXT_UPDATE_LOOP.md` - Context update protocol
- `12_CHANGELOG.md` - This file
- `13_DECISIONS_LOG.md` - Architecture decisions
- `14_GLOSSARY.md` - Terminology
- `15_AI_AGENT_GUIDE.md` - AI agent guide

### Verification
- All files created successfully
- Directory structure verified
- Content reviewed for completeness

### Next Steps
- Begin Phase 1: Project setup
- Set up Rust/Tauri project
- Implement core types

---

## Template for Future Entries

## [YYYY-MM-DD] - [Brief Description]

**Author**: [AI Agent Name/ID]
**Type**: Feature | Fix | Refactor | Docs | Test
**Module**: [Affected module]

### Changes
- [What was changed]
- [Why it was changed]
- [Impact on other modules]

### Files Modified
- `path/to/file.rs` - [description]
- `path/to/file.md` - [description]

### Verification
- [How the change was verified]
- [Tests added/updated]