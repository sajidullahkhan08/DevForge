# 07. Implementation Roadmap

> **Actual progress (2026-12-26)**: All implementation phases (0-8) were delivered in a single
> day: scaffold, core domain/registry/catalogue, storage/config/download, discovery/planning,
> platform/detection/verification/environment, install engine/queue, Tauri commands + React UI,
> projects/activation scripts, and release build/polish (v2.0.0). Post-release hardening then fixed
> the legacy Electron database collision (data dir moved to `DevForgeRust` + foreign-schema backup
> and recreate), enlarged the global typography scale, made Rust tests cross-platform, and added
> CI/release workflows that publish the NSIS installer from `v*` tags. The original month-based plan
> below is kept for historical context; see `PROJECT_CONTEXT.md`, `12_CHANGELOG.md` and
> `13_DECISIONS_LOG.md` (ADR-015) for what was actually built (for example, WinGet is invoked via its
> CLI rather than a REST API since no public REST API exists).

## 7.1 Overview

Total estimated time: 7-11 months
Team size: 1-2 developers
Approach: Incremental, feature-by-feature

## 7.2 Phase 1: Prototype (Months 1-2)

### Goal
Prove the concept with a minimal working version on Windows.

### Deliverables
1. Tauri project setup
2. Core type definitions
3. Discovery service (basic)
4. Installation service (basic)
5. Verification service (basic)
6. Simple UI (search + install + verify)

### Tasks

#### Week 1-2: Project Setup
- [ ] Install Rust, Tauri CLI, Node.js
- [ ] Create Tauri project with `cargo create-tauri-app`
- [ ] Configure Cargo.toml with core dependencies
- [ ] Configure tauri.conf.json
- [ ] Set up frontend (React + Vite + Tailwind)
- [ ] Verify dev server works

#### Week 3-4: Core Types
- [ ] Port `shared/types.ts` to Rust structs
- [ ] Port `shared/registry.ts` to Rust
- [ ] Port `shared/identity.ts` to Rust
- [ ] Port `shared/version.ts` to Rust (use semver)
- [ ] Add serde derives
- [ ] Add validation (at construction)

#### Week 5-6: Discovery Service
- [ ] Implement basic package registry loading
- [ ] Implement search with text matching
- [ ] Implement ranking and deduplication
- [ ] Implement version resolution
- [ ] Add caching
- [ ] Create Tauri commands

#### Week 7-8: Installation & Verification
- [ ] Implement download service (reqwest)
- [ ] Implement ZIP extraction (miniz_oxide)
- [ ] Implement basic installation flow
- [ ] Implement verification (command probing)
- [ ] Implement queue (basic)
- [ ] Create UI for search + install + verify

### Success Criteria
- [ ] Can search for packages
- [ ] Can install a package (ZIP extraction)
- [ ] Can verify installation
- [ ] Memory < 100 MB
- [ ] Launch < 2 seconds

## 7.3 Phase 2: Core Rewrite (Months 3-5)

### Goal
Replace all PowerShell dependencies with direct OS APIs. Add environment management.

### Deliverables
1. Windows Registry detection (Win32 API)
2. WinGet REST API integration
3. Environment variable management
4. Queue with full features
5. Dashboard
6. Profiles

### Tasks

#### Month 3: Platform Layer
- [ ] Implement Windows platform (Win32 API)
- [ ] Replace PowerShell registry scanning
- [ ] Replace PowerShell service detection
- [ ] Implement WinGet REST API client
- [ ] Implement environment variable management
- [ ] Implement PATH management

#### Month 4: Queue & Dashboard
- [ ] Implement full queue (cancel, retry, reorder)
- [ ] Implement progress reporting
- [ ] Implement dashboard aggregation
- [ ] Implement installed software view
- [ ] Implement activity tracking
- [ ] Implement settings management

#### Month 5: Profiles & Projects
- [ ] Port built-in profiles
- [ ] Implement profile installation
- [ ] Implement project pinning
- [ ] Implement activation script generation
- [ ] Implement history tracking
- [ ] Implement update checking

### Success Criteria
- [ ] Zero PowerShell dependencies
- [ ] Full environment management working
- [ ] Queue with all features
- [ ] Dashboard functional
- [ ] Memory < 80 MB
- [ ] Launch < 1 second

## 7.4 Phase 3: Full Rewrite (Months 6-9)

### Goal
Complete feature parity, add cross-platform support, optimize performance.

### Deliverables
1. macOS support
2. Linux support
3. Full feature parity
4. Performance optimization
5. Comprehensive testing

### Tasks

#### Month 6: macOS Support
- [ ] Implement macOS platform (Cocoa, Homebrew)
- [ ] Test all features on macOS
- [ ] Fix platform-specific issues
- [ ] Add macOS installer (DMG)

#### Month 7: Linux Support
- [ ] Implement Linux platform (apt, dnf, pacman)
- [ ] Test all features on Linux
- [ ] Fix platform-specific issues
- [ ] Add Linux packages (AppImage, deb)

#### Month 8: Feature Parity
- [ ] Compare with original feature list
- [ ] Implement missing features
- [ ] Fix bugs
- [ ] Improve error messages
- [ ] Improve UI/UX

#### Month 9: Optimization & Testing
- [ ] Profile memory usage
- [ ] Profile launch time
- [ ] Optimize hot paths
- [ ] Reduce binary size
- [ ] Write comprehensive tests
- [ ] Achieve > 80% coverage

### Success Criteria
- [ ] Feature parity > 90%
- [ ] Windows 100%, macOS 80%, Linux 60%
- [ ] Memory < 80 MB
- [ ] Launch < 1 second
- [ ] Binary < 20 MB
- [ ] Test coverage > 80%

## 7.5 Phase 4: Polish (Months 10-11)

### Goal
Final polish, documentation, release preparation.

### Deliverables
1. Final UI/UX polish
2. Complete documentation
3. Installer generation
4. Release

### Tasks

#### Month 10: Polish
- [ ] UI/UX review and improvements
- [ ] Accessibility improvements
- [ ] Performance tuning
- [ ] Bug fixing
- [ ] User testing

#### Month 11: Release
- [ ] Final testing on all platforms
- [ ] Create installers (NSIS, MSI, DMG, AppImage, deb)
- [ ] Write release notes
- [ ] Create documentation
- [ ] Publish release
- [ ] Set up update mechanism

### Success Criteria
- [ ] All tests passing
- [ ] Installers working on all platforms
- [ ] Documentation complete
- [ ] Release published
- [ ] User feedback positive

## 7.6 Risk Mitigation

### Technical Risks

| Risk | Probability | Impact | Mitigation |
|---|---|---|---|
| Rust learning curve | Medium | High | Start simple, use Tauri templates, pair programming |
| Cross-platform API gaps | High | Medium | Abstract early, feature flags, platform-specific tests |
| WinGet REST API changes | Medium | Medium | Fallback to CLI, version pinning, caching |
| Tauri limitations | Low | High | Evaluate early, have Electron fallback plan |
| Performance not meeting targets | Medium | High | Profile early, optimize critical paths |
| Missing original features | Low | Medium | Comprehensive SRS, feature parity tracking |

### Schedule Risks

| Risk | Probability | Impact | Mitigation |
|---|---|---|---|
| Underestimated complexity | High | High | Buffer time in each phase, prioritize P0 features |
| Scope creep | Medium | Medium | Strict feature freeze after Phase 2 |
| Testing takes longer | Medium | Medium | Start testing early, automate |
| Platform-specific bugs | High | Medium | Test on all platforms weekly |

## 7.7 Milestones

| Milestone | Target Date | Criteria |
|---|---|---|
| M1: Project Setup | Week 2 | Tauri dev server running |
| M2: Core Types | Week 4 | All types ported |
| M3: Discovery Working | Week 6 | Search + results |
| M4: Install Working | Week 8 | Install + verify |
| M5: Windows Complete | Month 5 | All features on Windows |
| M6: macOS Complete | Month 7 | All features on macOS |
| M7: Linux Complete | Month 8 | All features on Linux |
| M8: Feature Parity | Month 9 | > 90% parity |
| M9: Release Ready | Month 11 | Installers + docs |

## 7.8 Resource Requirements

### Development
- 1-2 Rust developers
- 1 frontend developer (React/TypeScript)
- 1 QA tester (part-time)

### Infrastructure
- Windows 10/11 dev machine
- macOS dev machine (or CI)
- Linux dev machine (or CI)
- GitHub Actions for CI/CD

### Tools
- Rust toolchain (rustup)
- Node.js 20+
- Tauri CLI
- VS Code + rust-analyzer
- Git

## 7.9 Success Metrics

| Metric | Target | Measurement |
|---|---|---|
| Memory Footprint | < 80 MB | Task Manager / top |
| Launch Time | < 1 second | Time from click to UI |
| Binary Size | < 20 MB | File size of executable |
| Test Coverage | > 80% | cargo-tarpaulin |
| Feature Parity | > 90% | Feature checklist |
| Crash Rate | < 1% | Error reporting |
| User Satisfaction | > 4.5/5 | User surveys |