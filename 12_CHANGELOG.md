# 12. Change Log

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