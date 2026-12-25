# DevForge - Rust Edition

## Project Identity

| Field | Value |
|---|---|
| **Project Name** | DevForge (Rust Edition) |
| **Repository** | `DevForge/` (inside original DevForge project) |
| **Target Platform** | Windows (primary), macOS (secondary), Linux (tertiary) |
| **Core Language** | Rust (backend) + TypeScript/React (frontend) |
| **Framework** | Tauri 2.x (WebView2/WKWebView/WebKit) |
| **Status** | Planning / Pre-Implementation |
| **Original Project** | DevForge (Electron/TypeScript) - Windows-only desktop app |

## What is DevForge?

DevForge is a desktop application that installs, verifies, configures, updates, and removes development tools (languages, runtimes, frameworks, compilers, databases, utilities) from a single validated, trustworthy catalogue.

### Core Value Proposition
- **One search** for everything
- **Validated installs only** - every package maps to a verified WinGet manifest or official HTTPS archive with SHA-256
- **Plans before actions** - dependency plans, topological ordering, cycle detection
- **Honest verification** - packages marked installed only after actual verification
- **Environment management** - careful PATH/variable management with backups and reversibility
- **Reproducible setups** - export/import version-pinned manifests; per-project `.devforge\activate.ps1`

### Why Rust Rewrite?

The original Electron/TypeScript version has significant resource overhead:
- ~200+ MB memory footprint at startup
- 2-3 second launch time
- 150+ MB binary size (with Electron)
- Windows-only (PowerShell + WinGet + Registry dependencies)
- Complex IPC layer with runtime Zod validation
- 30+ tightly coupled service classes

The Rust rewrite targets:
- 50-80 MB memory footprint at startup
- 0.5-1 second launch time
- 10-20 MB binary size
- Windows/macOS/Linux cross-platform support
- Compile-time type safety (replacing runtime Zod validation)
- Direct OS API calls (replacing PowerShell scripts)
- Single-process design (eliminating IPC overhead)

## Quick Navigation

| Document | Purpose |
|---|---|
| [PROJECT_CONTEXT.md](PROJECT_CONTEXT.md) | **START HERE** - Master context for any AI agent |
| [01_PROBLEM_STATEMENT.md](01_PROBLEM_STATEMENT.md) | Problem statement and original app analysis |
| [02_SRS.md](02_SRS.md) | Software Requirements Specification |
| [03_ARCHITECTURE.md](03_ARCHITECTURE.md) | System architecture |
| [04_TECH_STACK.md](04_TECH_STACK.md) | Technology stack decisions |
| [05_DESIGN_DECISIONS.md](05_DESIGN_DECISIONS.md) | Design decisions & rationale |
| [06_IMPROVEMENTS.md](06_IMPROVEMENTS.md) | Weaknesses & improvements |
| [07_ROADMAP.md](07_ROADMAP.md) | Implementation roadmap |
| [08_MODULE_SPECS/](08_MODULE_SPECS/) | Module-by-module specifications |
| [09_TESTING_STRATEGY.md](09_TESTING_STRATEGY.md) | Testing approach |
| [10_BUILD_DEPLOY.md](10_BUILD_DEPLOY.md) | Build & deployment |
| [11_CONTEXT_UPDATE_LOOP.md](11_CONTEXT_UPDATE_LOOP.md) | Self-updating context instructions |
| [12_CHANGELOG.md](12_CHANGELOG.md) | Change log |
| [13_DECISIONS_LOG.md](13_DECISIONS_LOG.md) | Architecture Decision Records |
| [14_GLOSSARY.md](14_GLOSSARY.md) | Domain terminology |
| [15_AI_AGENT_GUIDE.md](15_AI_AGENT_GUIDE.md) | Guide for AI agents |

## Status

- [x] Problem statement documented
- [x] SRS drafted
- [x] Architecture designed
- [x] Tech stack selected
- [x] Improvements identified
- [x] Roadmap created
- [ ] Module specs (in progress)
- [ ] Implementation started
- [ ] Testing framework
- [ ] Build pipeline
- [ ] First release

## Original Project Reference

The original Electron/TypeScript version is located at the parent directory:
```
../  (DevForge original - Electron/TypeScript/React)
```

Key original files to reference:
- `../README.md` - Original project documentation
- `../electron/main/services/` - Original service implementations
- `../shared/types.ts` - Original type definitions
- `../docs/` - Original documentation (ARCHITECTURE, DISCOVERY, INSTALLATION_ENGINE, etc.)
- `../packages/registry/` - Original package definitions
- `../packages/profiles/` - Original built-in profiles
- `../packages/identities.json` - Original canonical identities