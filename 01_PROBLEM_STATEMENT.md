# 01. Problem Statement

## 1.1 Background

DevForge is a desktop application that helps developers set up their development environments. The original version is built with Electron + TypeScript + React and is Windows-only.

## 1.2 Core Problem

Setting up a development environment is painful:
- Hunting through vendor websites for installers
- Guessing which version is current
- Manually editing PATH environment variable
- No verification that tools actually work
- No reproducibility across machines
- No per-project environment pinning

DevForge solves this by providing a single interface for discovering, installing, verifying, and managing development tools.

## 1.3 Original Implementation Issues

### 1.3.1 Resource Consumption
- **Memory**: 200+ MB at startup (Electron + Node.js + Chromium)
- **Launch**: 2-3 seconds cold start
- **Binary**: 150+ MB (Electron runtime bundled)
- **CPU**: Node.js event loop overhead for concurrent operations

### 1.3.2 Platform Limitations
- **Windows-Only**: PowerShell scripts, WinGet CLI, Windows Registry
- **No macOS/Linux**: Cannot run on developer machines running those OSes
- **WinGet Dependency**: Requires WinGet to be installed (not always present)

### 1.3.3 Architecture Complexity
- **Multi-Process**: Main + Preload + Renderer processes
- **IPC Overhead**: JSON serialization/deserialization for every call
- **Runtime Validation**: Zod schemas validated at runtime (not compile-time)
- **Service Proliferation**: 30+ service classes with tight coupling
- **Circular Dependencies**: Services depend on each other in complex ways

### 1.3.4 PowerShell Fragility
- **20+ Embedded Scripts**: Hard to test, maintain, and debug
- **String Parsing**: Parsing PowerShell JSON output is error-prone
- **Injection Risk**: Shell command construction requires careful escaping
- **Version Compatibility**: PowerShell scripts may break across PS versions
- **Performance**: Spawning PowerShell processes is slow (~100ms each)

### 1.3.5 Database Overhead
- **SQLite for Everything**: Even simple config stored in DB
- **Migration Complexity**: Schema evolution is painful
- **Locking Issues**: Concurrent access can cause locks
- **Backup/Recovery**: DB corruption recovery is complex

### 1.3.6 ZIP Extraction Safety
- **yauzl Library**: Has had security vulnerabilities
- **Custom Safety Checks**: Traversal, symlink, duplicate entry checks
- **Staging Directory**: Complex cleanup on failure
- **Race Conditions**: Extraction can be interrupted

### 1.3.7 Version Resolution Complexity
- **Multiple Functions**: compareVersions, highestVersion, isSameVersion
- **Provenance Tracking**: WinGet vs vendor feed vs catalogue
- **Stale PATH Probe**: Complex logic to prevent stale PATH
- **Edge Cases**: Pre-release, build metadata, etc.

## 1.4 Target Solution

### 1.4.1 Core Goals
1. **Minimize Resources**: <80 MB memory, <1s launch, <20 MB binary
2. **Cross-Platform**: Windows, macOS, Linux (where possible)
3. **Type Safety**: Compile-time guarantees (Rust)
4. **Direct OS APIs**: No shell scripts, no PowerShell
5. **Single Process**: No IPC overhead
6. **Simplified State**: Targeted storage, not DB-for-everything

### 1.4.2 Non-Goals (for v1)
- Mobile support
- Cloud sync
- User accounts
- Telemetry
- Plugin system

### 1.4.3 Success Criteria
- [ ] Memory footprint < 80 MB at startup
- [ ] Launch time < 1 second
- [ ] Binary size < 20 MB
- [ ] All core features working on Windows
- [ ] At least 80% of features working on macOS
- [ ] At least 60% of features working on Linux
- [ ] No PowerShell script dependencies
- [ ] No runtime validation needed
- [ ] Single-process architecture
- [ ] Comprehensive test coverage (>80%)

## 1.5 User Personas

### Persona 1: Junior Developer
- **Name**: Alex
- **Goal**: Set up development environment quickly
- **Pain**: Doesn't know which tools to install or how
- **Needs**: Guided setup, clear instructions, verification

### Persona 2: Senior Developer
- **Name**: Sam
- **Goal**: Reproduce exact environment across machines
- **Pain**: Manual PATH editing, version mismatches
- **Needs**: Version pinning, export/import, per-project scripts

### Persona 3: DevOps Engineer
- **Name**: Jordan
- **Goal**: Standardize team environments
- **Pain**: Inconsistent setups, manual configuration
- **Needs**: Profile templates, batch installation, verification

### Persona 4: Educator
- **Name**: Taylor
- **Goal**: Prepare student machines
- **Pain**: Time-consuming setup, troubleshooting
- **Needs**: One-click profiles, rollback, clear errors

## 1.6 Feature Requirements Summary

### Core Features (Must Have)
1. **Discovery**: Search and find development tools
2. **Installation**: Install tools with dependency resolution
3. **Verification**: Verify tools are actually installed and working
4. **Environment Management**: PATH and variable management
5. **Queue**: Installation queue with progress
6. **Dashboard**: Overview of installed tools and status

### Secondary Features (Should Have)
7. **Profiles**: Built-in environment profiles (Python, Web, etc.)
8. **Projects**: Per-project runtime pinning
9. **History**: Installation history and activity log
10. **Settings**: Configuration and preferences
11. **Updates**: Check for and apply updates

### Tertiary Features (Nice to Have)
12. **Export/Import**: Version-pinned manifests
13. **Rollback**: Uninstall and revert changes
14. **Notifications**: Desktop notifications
15. **Tray**: System tray integration

## 1.7 Constraints

### Technical Constraints
- Must use Tauri (not Electron)
- Must use Rust for backend
- Must support Windows 10+ (primary)
- Should support macOS 12+ (secondary)
- Should support Ubuntu 22.04+ (tertiary)

### Business Constraints
- Open source (MIT license)
- No telemetry
- No user accounts
- No cloud dependencies
- Local-first architecture

### Time Constraints
- Phase 1: 1-2 months
- Phase 2: 2-3 months
- Phase 3: 3-4 months
- Phase 4: 1-2 months
- Total: 7-11 months

## 1.8 Risks

| Risk | Probability | Impact | Mitigation |
|---|---|---|---|
| Rust learning curve | Medium | High | Start with simple modules, use Tauri templates |
| Cross-platform API gaps | High | Medium | Abstract OS-specific code, feature flags |
| WinGet REST API changes | Medium | Medium | Fallback to CLI, version pinning |
| Tauri limitations | Low | High | Evaluate early, have Electron fallback |
| Performance not meeting targets | Medium | High | Profile early, optimize critical paths |
| Missing original features | Low | Medium | Comprehensive SRS, feature parity tracking |

## 1.9 Success Metrics

- Memory footprint: < 80 MB
- Launch time: < 1 second
- Binary size: < 20 MB
- Test coverage: > 80%
- Feature parity: > 90%
- Cross-platform: Windows 100%, macOS 80%, Linux 60%
- User satisfaction: > 4.5/5 stars
- Bug rate: < 1% crash rate