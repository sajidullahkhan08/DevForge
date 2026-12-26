# PROJECT CONTEXT - MASTER DOCUMENT

> **CRITICAL**: Every AI agent working on this project MUST read this file first before making any changes. This file contains the complete context needed to understand the project, its goals, current state, and how to contribute.

## 1. Project Identity

- **Project**: DevForge Rust Edition
- **Purpose**: Rewrite of DevForge (Electron/TypeScript) in Rust using Tauri
- **Location**: `DevForge/` directory inside original DevForge project
- **Original Project**: `../` (parent directory - Electron/TypeScript/React version)

## 2. Core Problem Statement

DevForge is a Windows desktop application for managing development environments. The original Electron version has these critical issues:

1. **Resource Heavy**: 200+ MB memory, 2-3s launch, 150+ MB binary
2. **Windows-Only**: PowerShell + WinGet + Registry dependencies
3. **Complex IPC**: Electron main/preload/renderer split with Zod validation
4. **PowerShell Fragility**: 20+ embedded PS scripts, string parsing, injection risks
5. **Service Proliferation**: 30+ tightly coupled service classes
6. **No Cross-Platform**: Cannot run on macOS/Linux

## 3. Target Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    DevForge Rust Edition                          │
├─────────────────────────────────────────────────────────────────┤
│  Frontend (React + TypeScript)                                    │
│  └── Tauri WebView (WebView2/WKWebView/WebKit)                   │
│  └── Communicates via Tauri Commands (typed, no IPC)              │
├─────────────────────────────────────────────────────────────────┤
│  Backend (Rust)                                                   │
│  └── Tauri Core (window, tray, lifecycle)                         │
│  └── Service Modules (discovery, install, detection, etc.)         │
│  └── Direct OS APIs (Win32, macOS, Linux)                        │
│  └── SQLite (rusqlite) for persistent state                       │
│  └── Async Runtime (Tokio) for concurrent operations              │
└─────────────────────────────────────────────────────────────────┘
```

## 4. Key Improvements Over Original

| Aspect | Original | Rust Edition |
|---|---|---|
| Memory | 200+ MB | 50-80 MB |
| Launch Time | 2-3s | 0.5-1s |
| Binary Size | 150+ MB | 10-20 MB |
| Platform | Windows only | Win/Mac/Linux |
| Type Safety | Runtime (Zod) | Compile-time (Rust) |
| Shell Scripts | 20+ PS scripts | Direct OS APIs |
| IPC | Electron IPC + Zod | Tauri commands (typed) |
| Process Model | Multi-process | Single process |

## 5. Technology Stack (Locked)

### Backend (Rust)
- **Tauri 2.x** - Application framework
- **Tokio** - Async runtime
- **Serde** - Serialization/deserialization
- **Thiserror + Anyhow** - Error handling
- **Tracing** - Logging and diagnostics
- **Semver** - Version comparison
- **Reqwest** - HTTP downloads
- **Miniz_oxide** - ZIP extraction
- **Rusqlite** - SQLite database
- **Which** - Command finding
- **Url** - URL parsing

### Platform-Specific
- **Windows**: `windows` crate (Win32 API)
- **macOS**: `macos-sys` crate
- **Linux**: `linux-sys` crate

### Frontend
- **React 19** - UI framework
- **TypeScript 5.9** - Type safety
- **Vite** - Build tool
- **Tailwind CSS** - Styling
- **Radix UI** - Component library
- **Zustand** - State management
- **React Query** - Data fetching

## 6. Core Modules

1. **Discovery** - Identity-aware search, ranking, dedupe, caching
2. **Registry** - Curated package definitions
3. **Install** - Installation engine with queue, downloads, verification
4. **Download** - Streaming HTTPS downloads, checksums
5. **Detection** - Detection and verification engines
6. **Environment** - PATH and variable management
7. **Projects** - Per-project runtime pinning
8. **Catalogue** - Merged catalogue view
9. **Dashboard** - Aggregation from real records

## 7. Implementation Phases

### Phase 1: Prototype (1-2 months)
- Rust backend with Tauri minimal framework
- Keep existing Electron renderer (or React standalone)
- Implement core: discovery, installation, verification
- Windows-only initially

### Phase 2: Core Rewrite (2-3 months)
- Replace PowerShell calls with Win32 API
- Implement ZIP extraction with miniz_oxide
- Replace SQLite with rusqlite
- Add environment variable management
- Cross-platform core (abstract OS)

### Phase 3: Full Rewrite (3-4 months)
- Complete Tauri replacement of Electron
- Migrate renderer to standalone React
- Optimize crates, reduce dependencies
- Add macOS/Linux support
- Performance optimization

### Phase 4: Polish (1-2 months)
- UI/UX improvements
- Testing and QA
- Installer generation
- Documentation

## 8. Self-Updating Context Loop

### For AI Agents: How to Maintain Context

1. **ALWAYS read PROJECT_CONTEXT.md first** before any work
2. **Read relevant module spec** from `08_MODULE_SPECS/` before implementing
3. **After making changes**:
   - Update `12_CHANGELOG.md` with what was done
   - Update `13_DECISIONS_LOG.md` if architectural decisions made
   - Update module spec if implementation differs from spec
   - Update `PROJECT_CONTEXT.md` current state section
4. **Before starting new work**:
   - Check `12_CHANGELOG.md` for recent changes
   - Check `13_DECISIONS_LOG.md` for decisions made
   - Check module specs for current status
5. **Never assume context** - always verify by reading files

### Context Update Protocol

When you make a change:
1. Document WHAT you changed
2. Document WHY you changed it
3. Document HOW it affects other modules
4. Update relevant .md files
5. Add entry to CHANGELOG.md

### File Naming Convention

- `00_` prefix: Master/overview documents
- `01-15`: Core planning documents
- `08_MODULE_SPECS/`: Module-specific specs
- Each module spec has: Overview, Requirements, Design, Implementation Notes, Status

## 9. Current State

**Status**: v2.0.0 production release - legacy DB isolation, typography scale, green cross-platform CI and automated GitHub Release publishing complete
**Last Updated**: 2026-12-26

**Recent Changes**:
- Phase 1 complete: domain types, version/text/path utilities, registry service, 19-package starter catalogue (11 archive with real checksums, 8 WinGet) and 9 profiles. 22 tests passing.
- Phase 2 complete: SQLite database (migrations, installations, verification runs, activities, queue) + JSON config service + streaming HTTPS download service with SHA-256 verification, retry and progress callbacks.
- Phase 3 complete: discovery service (ranked identity-aware search, caching, refresh) and installation planner (dependency resolution, cycle detection, ordering, installed-aware actions, disk estimates).
- Phase 4 complete: Win32 platform layer (registry env/services/admin), best-effort Unix platform, detection service with TTL cache, verification service with parallel checks + persistence, environment service with preview/apply/backup/revert. 89 tests passing.
- Phase 5 complete: safe archive extraction (zip/tar.gz with traversal/symlink/size guards), install engine (download cache, extract, configure env, verify, record, rollback, WinGet/OfficialInstaller support, uninstall), serialized queue with progress events, pause/resume/cancel/retry/reorder, catalogue updater rewritten to scrape GitHub release pages with direct download URLs. 118 tests passing.
- Phase 6 complete: `AppContext` facade + 40+ typed Tauri commands with `queue:event` forwarding and runtime-mutable engine options; React 19 frontend MVP (custom Tailwind 4 primitives, HashRouter, Zustand + TanStack Query, event bridge) covering Dashboard, Discover, Installed, Profiles, Queue, Environment, History, Settings and a Projects placeholder. 132 Rust tests + 42 frontend tests passing; `npm run build` clean.
- Phase 7 complete: `ProjectService` (JSON project store, validated version pinning, project scanning with catalogue resolution, PowerShell + Bash activation script preview/generation with `{install_dir}` expansion and warnings), `AppContext` wrappers + 10 Tauri project commands, and a full Projects page (add/scan dialog with selectable suggestions, pin/unpin picker with installed-state badges, "Install pinned" plan review, script preview/copy/generate, remove confirm). 144 Rust tests + 47 frontend tests passing; `npm run build` clean.
- Phase 8 complete: app-level `ErrorBoundary` with reload recovery, skip-to-content link + focusable main, window background colour and meta tags, full NSIS bundle metadata, rewritten `README.md` and build/testing docs. `npx tauri build` produced `devforge.exe` (11.05 MB) and `DevForge_2.0.0_x64-setup.exe` (3.98 MiB); release exe smoke-tested with an isolated `DEVFORGE_DATA_DIR` (stayed alive at ~23-31 MB working set across runs; created `config.json` + `devforge.db`). 144 Rust tests + 49 frontend tests (13 files) passing; clippy/fmt clean.
- Production hardening (2026-12-26): fixed `Database error: Invalid column type Integer at index: 0, name: id` by moving the default data directory from `<user data>/DevForge` (same folder as the legacy Electron app's `%APPDATA%\devforge` on Windows) to `<user data>/DevForgeRust`, and hardening `Database::new` to validate table/column types, atomically back up incompatible databases to `devforge.db.bak` (with `-wal`/`-shm` sidecars) and recreate a fresh schema stamped with `PRAGMA application_id`. Enlarged the global type scale in `src/index.css` (Tailwind 4 `@theme`: xs 13px, sm 15px, base 17px, lg 20px, xl 24px, 2xl 30px, 3xl 36px) and replaced every arbitrary `text-[Npx]` utility with scale tokens; badge/step/list containers adjusted. Made Rust test fixtures platform-neutral (plus `resolve_path` for verification file checks) so Ubuntu CI passes 136 tests vs 146 on Windows; added `.github/workflows/release.yml` (tag `v*` / manual dispatch: tests, `npx tauri build`, installer artifact, GitHub Release) and upgraded CI actions to v7. 146 Rust tests (Windows) / 136 (Ubuntu WSL) + 49 frontend tests passing.

**Next Steps**:
1. Push tag `v2.0.0` (after CI is green) to trigger the `Release` workflow, which publishes `DevForge_2.0.0_x64-setup.exe` to GitHub Releases.
2. Optional future work: code-sign the installer, add auto-update, in-app database backup/restore, automated WebView2 E2E, and runtime validation/packaging on macOS and Linux.
3. Update the starter catalogue with `node scripts/update-archive-catalogue.mjs` when new releases are desired.

**Blockers**:
- None. (macOS/Linux cannot be runtime-tested on this Windows machine; implementations will be compile-checked/best-effort.)

## 10. Key Files to Reference from Original

When implementing, reference these original files:

| Original File | Purpose |
|---|---|
| `../shared/types.ts` | Core type definitions |
| `../shared/registry.ts` | Registry definitions |
| `../shared/identity.ts` | Canonical identities |
| `../shared/discovery.ts` | Discovery logic |
| `../shared/manifest.ts` | Manifest definitions |
| `../shared/winget.ts` | WinGet integration |
| `../shared/path-utils.ts` | PATH utilities |
| `../shared/project.ts` | Project pinning |
| `../shared/version.ts` | Version handling |
| `../electron/main/services/` | Service implementations |
| `../packages/registry/` | Package definitions |
| `../packages/profiles/` | Built-in profiles |
| `../packages/identities.json` | Canonical identities |
| `../docs/` | Original documentation |

## 11. Critical Rules for AI Agents

1. **NEVER modify the original Electron project** (parent directory)
2. **ALWAYS update context files** after making changes
3. **ALWAYS read relevant specs** before implementing
4. **NEVER assume dependencies** - verify they exist in Cargo.toml
5. **ALWAYS use Rust idioms** - don't translate TS patterns directly
6. **ALWAYS consider cross-platform** - don't hardcode Windows paths/APIs
7. **ALWAYS document decisions** in DECISIONS_LOG.md
8. **ALWAYS test** - run cargo test after changes
9. **NEVER skip error handling** - use Result<T, E> everywhere
10. **ALWAYS update CHANGELOG.md** after significant changes

## 12. Communication Protocol

- When you need to make a decision, document it in DECISIONS_LOG.md
- When you find a bug or issue, document it in CHANGELOG.md
- When you complete a feature, update the module spec status
- When you're unsure, ask the user rather than guessing
- When you make progress, update PROJECT_CONTEXT.md current state

## 13. Useful Commands

```bash
# Rust/Tauri development
cargo tauri dev          # Start dev server
cargo tauri build        # Build production
cargo test               # Run tests
cargo clippy             # Lint
cargo fmt                # Format
cargo doc                # Generate docs

# Check dependencies
cargo tree               # Dependency tree
cargo audit              # Security audit
```