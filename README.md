# DevForge - Rust Edition

DevForge is a lightweight desktop application that installs, verifies, configures, updates and
removes developer tools (languages, runtimes, utilities) from a curated catalogue. It also pins
tool versions per project and generates activation scripts for PowerShell and Bash.

Built with **Tauri 2** (Rust backend, WebView2/WKWebView/WebKit) and **React 19 + TypeScript +
Tailwind CSS 4**.

## Download

Windows installers are published on the
[GitHub Releases](https://github.com/sajidullahkhan08/DevForge/releases/latest) page as
`DevForge_<version>_x64-setup.exe` (per-user NSIS install, x64). The installer is currently
unsigned, so Windows SmartScreen shows an unknown-publisher prompt.

## Features

- **Catalogue & discovery** - ranked identity-aware search over a curated starter catalogue of
  archive packages (with real release URLs and SHA-256 checksums) and WinGet packages, plus 9
  built-in profiles.
- **Plan before install** - dependency-aware installation plans with ordering, cycle detection,
  installed-aware actions, disk estimates and admin/restart hints. Every install is reviewed in a
  shared plan dialog before entering the queue.
- **Serialized install queue** - live progress events, pause/resume, cancel, retry, retry all
  failed, reorder and clear finished. Archives are downloaded with checksum verification, safely
  extracted (zip/tar.gz with traversal and symlink guards) and recorded only after verification.
- **Honest verification & uninstall** - command/file/registry/service checks are recorded as
  verification runs; uninstall removes archived tool directories and cleans up managed PATH entries
  (WinGet uninstall is delegated to the `winget` CLI).
- **Environment management** - inspect and edit PATH and variables for the current user with
  previews, automatic per-change backups, revert and deduplication.
- **Projects** - add a project folder (with automatic toolchain detection from `.nvmrc`,
  `rust-toolchain.toml`, `go.mod`, `pyproject.toml`, `package.json`, `Cargo.toml`, `Dockerfile` and
  more), pin catalogue versions, review/install pinned tools, and generate
  `.devforge/activate.ps1` + `.devforge/activate.sh`. Activation scripts only modify the current
  shell session, prepending pinned tool directories to PATH and exporting pinned variables.
- **Dashboard, history, settings** - installed/verified/update counts, recent activity, system
  health, filterable audit history, theme (light/dark/system), install/download directories,
  verification and environment defaults, proxy and notification settings.

## Quick Start

Requirements: Rust (MSVC toolchain on Windows), Node.js 20+, and the platform WebView runtime
(WebView2 on Windows 10/11).

```bash
npm install
npm run tauri dev     # run the desktop app in development
npm test              # frontend tests (Vitest + Testing Library)
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build   # production build + NSIS installer
```

`npm run build` type-checks and builds the web frontend only. `cargo clippy --manifest-path
src-tauri/Cargo.toml --all-targets -- -D warnings` lints the backend.

The backend honours the `DEVFORGE_DATA_DIR` environment variable to relocate its data directory
(default: the platform user data directory under `DevForgeRust`, e.g. `%APPDATA%\DevForgeRust` on
Windows). It stores `config.json`, `devforge.db` (SQLite), `projects.json`, downloads and installed
tools there by default. The separate folder name keeps this edition away from the legacy Electron
DevForge's `%APPDATA%\devforge` (the same path on case-insensitive Windows); if a foreign or
incompatible `devforge.db` is ever found in the data directory, it is moved aside to
`devforge.db.bak` and a fresh database is created.

## Project Layout

```
src/                      React frontend
  components/ui/          custom Tailwind 4 primitives (Button, Card, Dialog, Tabs, ...)
  components/layout/      app shell (Sidebar, Header, MainLayout)
  components/install/     shared PlanDialog
  components/packages/    package cards + detail dialog
  components/environment/ environment preview dialog
  pages/                  Dashboard, Discover, Installed, Profiles, Projects, Queue,
                          Environment, History, Settings (+ page tests)
  hooks/                  React Query keys/hooks
  lib/                    types, typed Tauri commands, utils, navigation, event bridge
  store/                  Zustand UI + queue progress stores
  test/                   Vitest setup, fixtures, mock invoke helpers
src-tauri/                Rust backend
  src/types/              domain types (serde camelCase)
  src/utils/              version, text, path helpers
  src/storage/            SQLite database + JSON config
  src/services/           registry, discovery, planner, download, archive, install, queue,
                          detection, verification, environment, projects
  src/platform/           Platform trait, Win32 implementation, Unix best-effort + in-memory test
  src/context.rs          AppContext service facade (all command-facing logic)
  src/commands.rs         thin #[tauri::command] wrappers
  catalogue/              curated starter packages (archive.json, winget.json, profiles.json)
scripts/                  catalogue updater (scrapes GitHub release pages for real assets)
```

## Documentation

| Document | Purpose |
|---|---|
| [PROJECT_CONTEXT.md](PROJECT_CONTEXT.md) | **START HERE** - master context and current project state |
| [01_PROBLEM_STATEMENT.md](01_PROBLEM_STATEMENT.md) | Problem statement and original app analysis |
| [02_SRS.md](02_SRS.md) | Software Requirements Specification |
| [03_ARCHITECTURE.md](03_ARCHITECTURE.md) | System architecture |
| [04_TECH_STACK.md](04_TECH_STACK.md) | Technology stack decisions |
| [05_DESIGN_DECISIONS.md](05_DESIGN_DECISIONS.md) | Design decisions & rationale |
| [06_IMPROVEMENTS.md](06_IMPROVEMENTS.md) | Weaknesses & improvements over the Electron version |
| [07_ROADMAP.md](07_ROADMAP.md) | Implementation roadmap |
| [08_MODULE_SPECS/](08_MODULE_SPECS/) | Module-by-module specifications + implementation notes |
| [09_TESTING_STRATEGY.md](09_TESTING_STRATEGY.md) | Testing approach |
| [10_BUILD_DEPLOY.md](10_BUILD_DEPLOY.md) | Build, packaging & release notes |
| [11_CONTEXT_UPDATE_LOOP.md](11_CONTEXT_UPDATE_LOOP.md) | Self-updating context instructions |
| [12_CHANGELOG.md](12_CHANGELOG.md) | Change log (per phase) |
| [13_DECISIONS_LOG.md](13_DECISIONS_LOG.md) | Architecture Decision Records (ADR-001..ADR-015) |
| [14_GLOSSARY.md](14_GLOSSARY.md) | Domain terminology |
| [15_AI_AGENT_GUIDE.md](15_AI_AGENT_GUIDE.md) | Guide for AI agents |

## Status

- [x] Problem statement documented
- [x] SRS drafted
- [x] Architecture designed
- [x] Tech stack selected
- [x] Module specs + implementation notes
- [x] Implementation complete (Phases 0-8, v2.0.0)
- [x] Testing (Rust unit tests + frontend Vitest/Testing Library suite)
- [x] Release build & NSIS installer
- [x] First release

### Known Limitations

- Windows is the primary, fully supported platform. macOS/Linux compile and the Unix platform
  layer is best-effort (managed `unix_env.json` environment store, command/file-based detection);
  those runtimes have not been exercised on real macOS/Linux machines.
- WinGet installs depend on the `winget` CLI being available; OfficialInstaller packages are not
  part of the starter catalogue.
- Proxy settings take effect after restarting DevForge.
- The archive catalogue is a curated starter set (11 archive packages, 8 WinGet packages, 9
  profiles); update it with `node scripts/update-archive-catalogue.mjs`.
- Activation scripts are previewed and written on demand; they are not sourced automatically by
  your shell.
