# 12. Change Log

## [2026-12-26] - Production Hardening: Legacy Data Isolation, Typography, Cross-Platform CI & Release Automation

**Author**: AI Agent (OpenCode)
**Type**: Fix / Enhancement / Release
**Module**: Database / UI Renderer / Tests / CI-CD / Release

### Changes
- **Fixed Dashboard/Installed `Database error: Invalid column type Integer at index: 0, name: id`**: the legacy Electron app's database lives in `%APPDATA%\devforge` with `installations.id INTEGER PRIMARY KEY` and `PRAGMA user_version = 1`; the Rust edition's old `<user data dir>/DevForge` path resolved to the same folder on Windows, so migrations were skipped and integer ids failed to map as `String`. `default_data_dir()` now uses `<user data dir>/DevForgeRust` (`%APPDATA%\DevForgeRust` on Windows), isolating config, DB, projects, downloads and `unix_env.json` from the Electron app without touching its files.
- **Foreign/incompatible database recovery**: `Database::new` now validates the expected tables/columns/types (`EXPECTED_SCHEMA`) before trusting `user_version`. Empty databases are migrated as before; incompatible files are renamed to `devforge.db.bak` (next free `.bak.N`) together with `-wal`/`-shm` sidecars, then a fresh schema is created. New databases are stamped with `PRAGMA application_id` (`DFV2` / `0x44465632`); compatible unstamped databases are adopted and stamped. Added regression tests for legacy-schema backup/recreate and unstamped adoption.
- **App-wide larger typography**: defined a consistent Tailwind 4 `@theme` type scale in `src/index.css` (`xs` 13px, `sm` 15px, `base` 17px, `lg` 20px, `xl` 24px, `2xl` 30px, `3xl` 36px with matching line-heights) and set `body` to the base size. Replaced every arbitrary `text-[8px]`/`text-[10px]`/`text-[11px]`/`text-[13px]` utility across all pages and components with scale tokens; enlarged Sidebar/Header chrome to `h-16`, sidebar badges/icon containers, `PlanDialog` step number and `EnvironmentPage` index column to fit the larger type.
- **Cross-platform Rust tests for Ubuntu CI**: converted path/environment/platform test fixtures from hardcoded `C:\...`/`;` assumptions to host-neutral POSIX entries joined with the platform separator, kept Windows-only command tests under `#[cfg(windows)]`, and made verification file checks resolve template separators via `utils::path::resolve_path` (fixes the last Ubuntu failure in `file_checks_pass_and_fail`). Ubuntu now runs the applicable 136 tests (Windows runs 146, including `#[cfg(windows)]` tests).
- **CI & release automation**: updated `.github/workflows/ci.yml` actions to Node-24 versions (`actions/checkout@v7`, `actions/setup-node@v7`); added `.github/workflows/release.yml` triggered by `v*` tags and manual `workflow_dispatch` with `contents: write`: runs frontend + Rust tests, `npx tauri build`, uploads the NSIS installer artifact, and on tags publishes a GitHub Release with `DevForge_2.0.0_x64-setup.exe` via `softprops/action-gh-release@v3`.
- Updated `README.md` (download section, `DevForgeRust` data path and foreign-DB backup behaviour), `05_DESIGN_DECISIONS.md`, `07_ROADMAP.md`, `PROJECT_CONTEXT.md`, `08_MODULE_SPECS/05_DATABASE.md`, `08_MODULE_SPECS/11_UI_RENDERER.md`, `09_TESTING_STRATEGY.md`, `10_BUILD_DEPLOY.md` and `13_DECISIONS_LOG.md` (ADR-015; corrected ADR-014 data-dir note).

### Files Created
- `.github/workflows/release.yml`

### Files Modified
- `src-tauri/src/types/settings.rs`, `src-tauri/src/storage/database.rs`, `src-tauri/src/services/environment.rs`, `src-tauri/src/services/verification.rs`, `src-tauri/src/platform/mod.rs`, `src-tauri/src/context.rs`, `src-tauri/src/utils/path.rs`
- `src/index.css`, `src/components/layout/{Header,Sidebar}.tsx`, `src/components/install/PlanDialog.tsx`, `src/components/packages/{PackageCard,PackageDetailDialog}.tsx`, `src/components/environment/EnvPreviewDialog.tsx`, `src/components/ui/{Badge,Input,Tabs}.tsx`
- `src/pages/{Dashboard,Discover,Environment,History,Installed,Profiles,Projects,Queue,Settings}Page.tsx`
- `.github/workflows/ci.yml`
- `README.md`, `05_DESIGN_DECISIONS.md`, `07_ROADMAP.md`, `PROJECT_CONTEXT.md`, `08_MODULE_SPECS/05_DATABASE.md`, `08_MODULE_SPECS/11_UI_RENDERER.md`, `09_TESTING_STRATEGY.md`, `10_BUILD_DEPLOY.md`, `12_CHANGELOG.md`, `13_DECISIONS_LOG.md`

### Verification
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check` - clean.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` - clean.
- `cargo test --manifest-path src-tauri/Cargo.toml` - 146 tests passed on Windows; Ubuntu 24.04 WSL (`cargo test` with the Linux Tauri dependencies) - 136 tests passed, 0 failed.
- `npm run build` - TypeScript strict check + Vite production build passed.
- `npm test` - 13 test files, 49 tests passed.
- Release exe smoke test against a temp copy of the legacy Electron database: incompatible `devforge.db` moved to `devforge.db.bak` (with WAL/SHM sidecars), fresh database created, app stayed running; legacy files at `%APPDATA%\devforge` were not modified.
- GitHub Actions `CI` and `Release` workflows verified after pushing `main` and tag `v2.0.0`; the GitHub Release contains `DevForge_2.0.0_x64-setup.exe`.

### Consequences
**Positive**: Upgrading users with legacy Electron data no longer see Dashboard/Installed database errors; any foreign DB is preserved as a backup and self-healed; every screen and shared component uses one larger type scale; Windows and Linux CI pass the same suite; pushing a version tag publishes the installer automatically.

**Negative**: An earlier Rust build's data in `%APPDATA%\DevForge` is not migrated automatically (it remains on disk); the `.bak` file is not surfaced in the UI; the Windows installer is still unsigned (SmartScreen warning) and CI publishes only the Windows NSIS bundle.

---

## [2026-12-26] - Phase 8: Release Build, Smoke Test & Final Polish

**Author**: AI Agent (OpenCode)
**Type**: Release
**Module**: UI Renderer / Release / Documentation

### Changes
- Added an app-level `ErrorBoundary` (`src/components/ErrorBoundary.tsx`) around the providers and router in `App.tsx`: a render error now shows an accessible recovery card with details and a **Reload DevForge** action instead of a blank window. Covered by `ErrorBoundary.test.tsx`.
- Accessibility and shell polish: skip-to-content link plus focusable `<main id="main-content">` in `MainLayout`, window background colour in `tauri.conf.json`, description/theme-color meta in `index.html`.
- Release metadata: NSIS bundle publisher/copyright/category/short and long descriptions/homepage in `tauri.conf.json`, and identifier changed from `com.devforge.app` to `com.devforge.desktop` to clear the `.app` macOS bundle-extension build warning; version `2.0.0` verified consistent across `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
- Rewrote `README.md` for the delivered app (features, quick start, layout, documentation index, status and known limitations) and documented the actual build/release process in `10_BUILD_DEPLOY.md`; added an actual-progress note to `07_ROADMAP.md` and an implementation-testing section to `09_TESTING_STRATEGY.md`.
- Release build (`npx tauri build`): produced `src-tauri/target/release/devforge.exe` (11.05 MB) and `src-tauri/target/release/bundle/nsis/DevForge_2.0.0_x64-setup.exe` (3.98 MiB, x64, current-user install).
- Smoke test of the release binary: launched with `DEVFORGE_DATA_DIR` pointed at a temp directory; the process stayed alive for 8s at ~23-31 MB working set across runs and initialised `config.json` plus `devforge.db` (SQLite schema via WAL). The NSIS installer was built but not executed in this session, and interactive GUI flows are covered by the Vitest/Testing Library suite rather than automated desktop UI tests.

### Files Created
- `src/components/ErrorBoundary.tsx`
- `src/components/ErrorBoundary.test.tsx`

### Files Modified
- `src/App.tsx`, `src/components/layout/MainLayout.tsx`, `index.html`, `src-tauri/tauri.conf.json`
- `README.md`, `PROJECT_CONTEXT.md`, `07_ROADMAP.md`, `09_TESTING_STRATEGY.md`, `10_BUILD_DEPLOY.md`, `12_CHANGELOG.md`, `13_DECISIONS_LOG.md`, `08_MODULE_SPECS/05_DATABASE.md`, `08_MODULE_SPECS/10_PROJECTS.md`, `08_MODULE_SPECS/11_UI_RENDERER.md`

### Verification
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check` - clean.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` - clean.
- `cargo test --manifest-path src-tauri/Cargo.toml` - 144 tests passed.
- `npm run build` - TypeScript strict check + Vite production build passed.
- `npm test` - 13 test files, 49 tests passed.
- `npx tauri build` - release exe + NSIS installer built; smoke test passed as described above.

---

## [2026-12-25] - Phase 7: Projects, Activation Scripts & Workflow Polish

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: Projects / Commands / UI Renderer

### Changes
- Added project domain types (`types/project.rs`): `ScriptPlatform` (Windows/Unix), `ProjectConfig` (id, name, canonical path, `pinnedVersions` map), `ActivationScript`, `ProjectActivation` (both scripts + warnings), `ProjectSuggestion`, `ProjectScanResult`.
- Added `ProjectService` (`services/projects.rs`):
  - JSON store at `<data_dir>/projects.json` (atomic tmp+rename writes, sorted listing, corrupt files backed up as `projects.json.bak` and replaced with an empty list). Project paths are canonicalised (Windows verbatim prefix stripped) and duplicates rejected; empty names default to the folder name.
  - Validated pinning/unpinning: package ids and versions must exist in the catalogue; re-pinning switches versions; `plan_requests` builds version-pinned install requests for the existing planner.
  - Activation script generation: previews without side effects and writes `.devforge/activate.ps1` + `.devforge/activate.sh`. PATH entries come from the package's environment templates (`{install_dir}` expanded; for archive packages defaults to `<install_root>/<package_id>/<version>`, or the recorded install directory when the pinned version is the active installation). Unix entries use forward slashes and both scripts dedupe and check directories at runtime. Pinned variables are exported with safe PowerShell/Bash quoting. Pins that cannot map to a versioned directory (e.g. WinGet/OfficialInstaller without a matching active install), stale pins and not-yet-installed archive directories produce explicit warnings.
  - Project scanning: detects `.nvmrc`, `.node-version`, `.python-version`, `rust-toolchain(.toml)`, `.tool-versions`, `go.mod` (`go` directive), `pyproject.toml` (`requires-python`) and manifest presence hints (`package.json`, `deno.json(c)`, `bun.lock(b)`, `requirements.txt`/`setup.py`, `Cargo.toml`, `build.zig`, `Dockerfile`, `uv.lock`); resolves exact or highest prefix-matching catalogue versions and falls back to the latest with notes for unmatched requests.
- Wired projects into `AppContext` (list/get/scan/create/delete/pin/unpin/plan/activation preview/generate scripts, with project activity logging) and added 10 typed Tauri commands (`projects_list`, `project_get`, `project_scan`, `project_create`, `project_delete`, `project_pin_version`, `project_unpin_version`, `project_plan`, `project_activation_preview`, `project_generate_scripts`).
- Replaced the Projects placeholder with a full page: project list + detail card, add-project dialog with folder scan and selectable suggested pins, package/version picker with pin/unpin and installed-version badges, "Install pinned" plan review through the shared `PlanDialog`, and a PowerShell/Bash activation script preview with warnings, clipboard copy, and Generate scripts action.
- Added frontend command wrappers, types, query keys and a `useCatalogue` helper; added `ProjectsPage.test.tsx` (empty state, previews/generation/planning, pin/unpin, scan + create, delete confirm) and project test fixtures.

### Files Created
- `src-tauri/src/services/projects.rs`
- `src/pages/ProjectsPage.test.tsx`

### Files Modified
- `src-tauri/src/types/project.rs`, `src-tauri/src/services/mod.rs`, `src-tauri/src/context.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`
- `src/lib/types.ts`, `src/lib/tauri.ts`, `src/hooks/useDevForge.ts`, `src/pages/ProjectsPage.tsx`, `src/test/fixtures.ts`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` - 144 tests passed.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` - clean.
- `npm run build` - TypeScript strict check + Vite production build passed.
- `npm test` - 12 test files, 47 tests passed.

---

## [2026-12-25] - Phase 6: Tauri Command Layer & React Frontend MVP

**Author**: AI Agent (OpenCode)
**Type**: Feature
**Module**: Commands / Context / UI Renderer

### Changes
- Added `AppContext` (`src-tauri/src/context.rs`): owns the data directory, database, config, registry, discovery, detection, verification, environment, download, install engine and queue services and exposes every command-facing operation (search/refresh/package lookup, profiles + profile planning, installation planning/execution/quick install, uninstall, verify + verification history, installed views with optional detection refresh, updates, dashboard aggregation, system health, detection, environment preview/apply/revert/list/get/set/remove, settings get/update/reset, queue snapshot/enqueue/pause/resume/cancel/retry/retry-all/remove/reorder/clear-finished, history list/clear). Ships 12 unit tests covering the facade end-to-end (including profile plans, quick install dispatch, environment backups, settings reset and queue controls).
- Added `commands.rs`: 40+ typed Tauri commands with camelCase-serialized `CommandError { kind, message }`; blocking work is offloaded via `tokio::task::spawn_blocking`. `install_package` returns `InstallDispatch { plan, items }`.
- Wired `lib.rs`: builds the managed `AppContext` (honours `DEVFORGE_DATA_DIR`), spawns the queue worker on the Tauri async runtime, forwards `QueueEvent`s to the webview as `queue:event`, and registers the full command handler list plus `app_info`.
- Install engine now supports live settings: `InstallEngineOptions` is held behind an `RwLock` with `options()`/`set_options()` so saving settings changes the install directory, environment scope, verification and download cache for subsequent installs. Updates replace the previous version's managed directory only after the new installation is recorded (`Database::record_installation_replacing`), swapping PATH entries and reverting new environment entries if verification/recording fails.
- Config defaults are now rooted under the resolved data directory (`default_config_for`) and `settings_reset` restores directories beneath it. Queue worker loop is exposed as `QueueService::run()` for spawning.
- Built the React 19 frontend MVP with Tailwind CSS 4 CSS-variable theming (light/dark/system), custom styled primitives (Button, Card, Badge, Input, Select, Switch, Progress, Dialog, Tabs, Alert, EmptyState, Spinner), Zustand UI store, TanStack Query setup and a typed `commands` bridge mirroring the Rust JSON shapes.
- Implemented the app shell: collapsible sidebar with grouped navigation and queue badge, header with route metadata, queue status pill, admin badge and theme toggle, `queue:event` bridge with toast notifications and cache invalidation, Ctrl/Cmd+B sidebar shortcut, global plan review dialog.
- Implemented pages: Dashboard (stats, updates, recent installs, activity, system health), Discover (ranked search, category filter, `/` shortcut, catalogue refresh, package cards + details, review or quick install), Installed (verify, verification history dialog, update review, uninstall confirm, detection refresh), Profiles (optional package toggle, review plan), Queue (live progress, pause/resume, cancel, retry, retry all failed, reorder, remove, clear finished), Environment (PATH/variable editors with preview dialog, backups + revert), History (filters, search, clear), Settings (appearance, installation, environment defaults, network, notifications, reset), Projects (placeholder ahead of Phase 7).
- Added Vitest + Testing Library coverage for the utilities, plan dialog, dashboard, discover, installed, profiles, queue, environment, history, settings, sidebar and the Tauri mock harness.

### Files Created
- `src-tauri/src/context.rs`, `src-tauri/src/commands.rs`
- `src/lib/{types,tauri,utils,navigation,events}.ts`
- `src/store/appStore.ts`, `src/hooks/{useDevForge,usePlanInstaller}.ts`
- `src/components/ui/*`, `src/components/layout/{MainLayout,Sidebar,Header}.tsx`, `src/components/install/PlanDialog.tsx`, `src/components/packages/{PackageCard,PackageDetailDialog}.tsx`, `src/components/environment/EnvPreviewDialog.tsx`
- `src/pages/*.tsx` + page tests, `src/test/{fixtures.ts,helpers.tsx,setup.ts}`

### Verification
- `cargo test --manifest-path src-tauri/Cargo.toml` - 132 tests passed.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` - clean.
- `npm run build` - TypeScript strict check + Vite production build passed.
- `npm test` - 11 test files, 42 tests passed.

---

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