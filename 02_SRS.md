# 02. Software Requirements Specification (SRS)

## 2.1 Introduction

This document specifies the software requirements for DevForge Rust Edition. It is derived from the original DevForge application and the identified improvements.

## 2.2 System Overview

DevForge is a desktop application for managing development environments. It provides:
- Discovery of development tools
- Installation with dependency resolution
- Verification of installations
- Environment variable management
- Project-specific runtime pinning
- Dashboard and history tracking

## 2.3 Functional Requirements

### 2.3.1 Discovery Module

#### FR-DIS-001: Identity-Aware Search
- System shall search packages by identity, not just name
- System shall normalize software text for matching
- System shall support fuzzy matching with scoring
- System shall merge results from multiple sources (catalogue, WinGet, vendor feeds)

#### FR-DIS-002: Ranking and Deduplication
- System shall rank results by relevance score
- System shall deduplicate packages by canonical identity
- System shall preserve source provenance in results
- System shall cache search results for performance

#### FR-DIS-003: Version Resolution
- System shall resolve available versions from multiple sources
- System shall compare versions using semantic versioning
- System shall identify newest version across sources
- System shall track version provenance (source)

#### FR-DIS-004: Compatibility Checking
- System shall check architecture compatibility (x64, x86, arm64)
- System shall check OS compatibility
- System shall filter incompatible packages
- System shall warn about compatibility issues

### 2.3.2 Installation Module

#### FR-INS-001: Installation Planning
- System shall generate installation plans before executing
- System shall resolve dependencies (required and optional)
- System shall detect circular dependencies
- System shall topologically order installation steps
- System shall estimate disk space requirements
- System shall detect already-installed packages

#### FR-INS-002: Installation Execution
- System shall execute installations via serialized queue
- System shall support cancellation at any stage
- System shall support retry on failure
- System shall support reordering queue items
- System shall report real progress (not fake)
- System shall handle installation errors gracefully

#### FR-INS-003: Installation Methods
- System shall support WinGet installation
- System shall support verified archive extraction
- System shall support official installer execution
- System shall support project recipe installation
- System shall select best method automatically

#### FR-INS-004: Post-Installation Configuration
- System shall configure environment variables
- System shall update PATH
- System shall run post-install scripts
- System shall verify installation success
- System shall mark package as installed only after verification

### 2.3.3 Detection Module

#### FR-DET-001: Software Detection
- System shall detect installed software via multiple methods:
  - Windows Registry scanning
  - WinGet list querying
  - Command output probing
  - File presence checking
  - Windows service checking
- System shall return detection confidence level
- System shall cache detection results

#### FR-DET-002: Version Detection
- System shall extract version from detection evidence
- System shall compare detected vs available versions
- System shall identify outdated packages
- System shall identify externally-installed packages

### 2.3.4 Verification Module

#### FR-VER-001: Installation Verification
- System shall verify installations using multiple checks:
  - Command execution and output
  - File presence
  - Registry entries
  - Windows services
  - WinGet listings
- System shall run verification checks in parallel where possible
- System shall report detailed verification results

#### FR-VER-002: Verification Outcomes
- System shall classify verification as:
  - Verified (all checks passed)
  - Partial (some checks passed)
  - Failed (no checks passed)
  - Unknown (not yet verified)
- System shall store verification history

### 2.3.5 Environment Module

#### FR-ENV-001: PATH Management
- System shall add entries to PATH (user or system scope)
- System shall remove entries from PATH
- System shall deduplicate PATH entries
- System shall preserve unrelated PATH entries
- System shall backup PATH before changes
- System shall support individual reversal of changes

#### FR-ENV-002: Variable Management
- System shall set environment variables (user or system scope)
- System shall remove environment variables
- System shall preview changes before applying
- System shall validate variable names and values
- System shall support dry-run mode

#### FR-ENV-003: Environment Templates
- System shall provide environment templates for common setups
- System shall apply templates in one operation
- System shall backup before applying templates
- System shall support template customization

### 2.3.6 Queue Module

#### FR-QUE-001: Queue Management
- System shall maintain installation queue
- System shall persist queue state across restarts
- System shall support queue item reordering
- System shall support queue item cancellation
- System shall support queue item retry
- System shall report queue status

#### FR-QUE-002: Queue Execution
- System shall execute queue items serially
- System shall report progress per item
- System shall handle item failures without stopping queue
- System shall support pause/resume
- System shall notify on completion/failure

### 2.3.7 Dashboard Module

#### FR-DAS-001: Dashboard Overview
- System shall display installed packages count
- System shall display pending updates count
- System shall display queue status
- System shall display recent activity
- System shall display system health

#### FR-DAS-002: Installed Software View
- System shall list all installed packages
- System shall show version information
- System shall show verification status
- System shall support filtering and sorting
- System shall support bulk operations

### 2.3.8 Projects Module

#### FR-PRJ-001: Project Pinning
- System shall generate per-project activation scripts
- System shall pin specific tool versions per project
- System shall create `.devforge/activate.ps1` (Windows)
- System shall create `.devforge/activate.sh` (Unix)
- System shall support version switching

### 2.3.9 Profiles Module

#### FR-PRO-001: Built-in Profiles
- System shall provide built-in profiles:
  - Python Development
  - JavaScript/Node.js Development
  - Web Development
  - MERN Stack
  - Java Development
  - C/C++ Development
  - Database Development
- System shall install all profile components
- System shall support optional components
- System shall verify profile completion

#### FR-PRO-002: Custom Profiles
- System shall allow creating custom profiles
- System shall validate profile definitions
- System shall support profile export/import
- System shall support profile sharing

### 2.3.10 History Module

#### FR-HIS-001: Activity Tracking
- System shall log all installation activities
- System shall log all configuration changes
- System shall log all detection events
- System shall support activity filtering
- System shall support activity search

#### FR-HIS-002: Installation History
- System shall track installation history per package
- System shall track version changes
- System shall support rollback to previous version
- System shall preserve installation logs

### 2.3.11 Settings Module

#### FR-SET-001: Application Settings
- System shall support theme selection (dark/light/system)
- System shall support startup page selection
- System shall support install directory configuration
- System shall support install scope (user/system)
- System shall support download directory configuration
- System shall support concurrent download limit (1-3)
- System shall support proxy configuration
- System shall support notification preferences

### 2.3.12 Updates Module

#### FR-UPD-001: Update Checking
- System shall check for package updates
- System shall check upstream versions
- System shall display update badges
- System shall support bulk updates
- System shall support update scheduling

## 2.4 Non-Functional Requirements

### 2.4.1 Performance Requirements

| Metric | Target | Measurement |
|---|---|---|
| Memory Footprint | < 80 MB at startup | Task Manager / top |
| Launch Time | < 1 second | Time from click to UI |
| Binary Size | < 20 MB | File size of executable |
| Search Response | < 500 ms | Time to first results |
| Installation Progress | Real-time | Progress updates every 100ms |
| Database Query | < 50 ms | Query execution time |

### 2.4.2 Reliability Requirements
- System shall handle network failures gracefully
- System shall recover from crashes without data loss
- System shall validate all downloads with checksums
- System shall backup before destructive operations
- System shall support rollback on failure

### 2.4.3 Security Requirements
- System shall use HTTPS-only downloads
- System shall verify SHA-256 checksums
- System shall validate archive extraction (no traversal, symlinks)
- System shall not execute arbitrary shell commands
- System shall sanitize all user inputs
- System shall run with least privileges
- System shall not collect telemetry

### 2.4.4 Usability Requirements
- System shall provide clear error messages
- System shall provide progress indicators
- System shall support keyboard navigation
- System shall support dark/light themes
- System shall be accessible (WCAG 2.1 AA)

### 2.4.5 Compatibility Requirements
- **Windows**: Windows 10 21H2+, Windows 11
- **macOS**: macOS 12+ (Monterey)
- **Linux**: Ubuntu 22.04+, Fedora 38+, Arch Linux
- **Architecture**: x64, arm64 (where supported)

### 2.4.6 Maintainability Requirements
- Code shall follow Rust idioms and best practices
- Code shall have > 80% test coverage
- Code shall use Clippy for linting
- Code shall use Rustfmt for formatting
- Documentation shall be comprehensive

## 2.5 System Interfaces

### 2.5.1 User Interface
- Desktop GUI using Tauri WebView
- React-based frontend
- Responsive design (min 1024x768)
- System tray integration

### 2.5.2 Operating System Interface
- **Windows**: Win32 API, Registry, WinGet REST API
- **macOS**: Cocoa, Homebrew API, system frameworks
- **Linux**: D-Bus, package managers (apt, dnf, pacman)

### 2.5.3 Network Interface
- HTTPS for all downloads
- REST API for WinGet (Windows)
- GitHub Releases API for vendor feeds
- Proxy support

### 2.5.4 Database Interface
- SQLite for persistent state
- JSON for configuration
- File system for logs and caches

## 2.6 Constraints

### 2.6.1 Technical Constraints
- Must use Tauri 2.x
- Must use Rust 1.75+
- Must use React 19+
- Must support Windows 10+
- Should support macOS 12+
- Should support Linux (major distros)

### 2.6.2 Business Constraints
- Open source (MIT license)
- No telemetry
- No user accounts
- No cloud dependencies
- Local-first

### 2.6.3 Regulatory Constraints
- GDPR compliant (no data collection)
- No PII storage
- Local data only

## 2.7 Traceability Matrix

| Requirement | Module | Priority | Status |
|---|---|---|---|
| FR-DIS-001 to FR-DIS-004 | Discovery | P0 | Not Started |
| FR-INS-001 to FR-INS-004 | Installation | P0 | Not Started |
| FR-DET-001 to FR-DET-002 | Detection | P0 | Not Started |
| FR-VER-001 to FR-VER-002 | Verification | P0 | Not Started |
| FR-ENV-001 to FR-ENV-003 | Environment | P1 | Not Started |
| FR-QUE-001 to FR-QUE-002 | Queue | P0 | Not Started |
| FR-DAS-001 to FR-DAS-002 | Dashboard | P1 | Not Started |
| FR-PRJ-001 | Projects | P2 | Not Started |
| FR-PRO-001 to FR-PRO-002 | Profiles | P1 | Not Started |
| FR-HIS-001 to FR-HIS-002 | History | P2 | Not Started |
| FR-SET-001 | Settings | P1 | Not Started |
| FR-UPD-001 | Updates | P2 | Not Started |