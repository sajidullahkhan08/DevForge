# Module Spec: Detection

## Overview

The Detection module identifies installed software using multiple methods (registry, WinGet, command probing, file presence, services) and returns confidence-scored results.

## Requirements

### FR-DET-001: Software Detection
- Detect via Windows Registry
- Detect via WinGet list
- Detect via command output
- Detect via file presence
- Detect via Windows services
- Return confidence level
- Cache results

### FR-DET-002: Version Detection
- Extract version from evidence
- Compare detected vs available
- Identify outdated packages
- Identify externally-installed packages

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionResult {
    pub installed: bool,
    pub version: Option<String>,
    pub install_dir: Option<PathBuf>,
    pub source: DetectionSource,
    pub evidence: Vec<String>,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DetectionSource {
    Database,
    Registry(RegistryEntry),
    WinGet(WinGetPackage),
    CommandOutput(CommandResult),
    FilePresence(PathBuf),
    Service(ServiceInfo),
    NotInstalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Confidence {
    None,
    Low,
    Medium,
    High,
    Certain,
}
```

### Service

```rust
pub struct DetectionService {
    ctx: Arc<AppContext>,
    cache: RwLock<DetectionCache>,
}

impl DetectionService {
    pub async fn detect(&self, package: &PackageDefinition) -> Result<DetectionResult>;
    pub async fn detect_all(&self) -> Result<Vec<(String, DetectionResult)>>;
    pub async fn detect_batch(&self, packages: &[PackageDefinition]) -> Result<Vec<DetectionResult>>;
}
```

### Detection Priority Chain

```rust
pub async fn detect(&self, pkg: &PackageDefinition) -> Result<DetectionResult> {
    // 1. Check our database first (fastest, highest confidence)
    if let Some(result) = self.check_database(pkg).await? {
        return Ok(result);
    }
    
    // 2. Check Windows Registry (Win32 API)
    if let Some(result) = self.check_registry(pkg).await? {
        return Ok(result);
    }
    
    // 3. Check WinGet (REST API)
    if let Some(result) = self.check_winget(pkg).await? {
        return Ok(result);
    }
    
    // 4. Probe command output
    if let Some(result) = self.check_command(pkg).await? {
        return Ok(result);
    }
    
    // 5. Check file presence
    if let Some(result) = self.check_files(pkg).await? {
        return Ok(result);
    }
    
    // 6. Not installed
    Ok(DetectionResult {
        installed: false,
        source: DetectionSource::NotInstalled,
        confidence: Confidence::Certain,
        ..Default::default()
    })
}
```

### Registry Scanning (Windows)

```rust
#[cfg(windows)]
fn scan_uninstall_registry() -> Vec<RegistryEntry> {
    use windows::Win32::Registry::*;
    
    let mut entries = Vec::new();
    
    // Scan HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall
    // Scan HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall
    // For 32-bit: HKLM\Software\WOW6432Node\...
    
    // Use RegEnumKeyEx, RegQueryValueEx
    // Type-safe, no string parsing
    
    entries
}
```

## Implementation Notes

### Original Reference
- `../electron/main/services/detection/SoftwareDetector.ts` - Full detector

### Key Improvements
1. Direct Win32 API (no PowerShell)
2. Enum-based detection sources (not strings)
3. Clear priority chain (not scattered logic)
4. Simpler caching (TTL-based)

### Cross-Platform Considerations
- Windows: Registry + WinGet + Services
- macOS: Homebrew + system frameworks + /Applications
- Linux: Package managers + /usr/bin + systemd

## Status

- [x] Types defined
- [x] Registry scanning (Windows)
- [~] WinGet integration (used by verification; detection relies on commands/registry/database)
- [x] Command probing
- [x] File presence
- [x] Service detection
- [x] Caching
- [x] Tauri commands
- [x] Frontend integration
- [x] Tests written

### Implementation Notes (2026-12-25)
- Phase 6: `detection_detect`, `detection_detect_all` and `installed_list(refresh)` commands; the Installed page has a "Refresh detection" action and Dashboard/Discover read installed views.
- Implemented in `src-tauri/src/services/detection.rs` with a 30s TTL cache (`invalidate`/`invalidate_all`). Priority: database active install → registry keys (reads `DisplayVersion`/`Version`/default + `InstallLocation`/`InstallPath`) → command probes (8s timeout) → file presence → services. WinGet listing is executed by `VerificationService` as a `WinGet` check rather than during detection to keep batch detection fast.