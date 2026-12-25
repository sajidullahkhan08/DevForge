# Module Spec: Projects

## Overview

The Projects module handles per-project runtime pinning and activation script generation.

## Requirements

- Generate per-project activation scripts
- Pin specific tool versions per project
- Create `.devforge/activate.ps1` (Windows)
- Create `.devforge/activate.sh` (Unix)
- Support version switching
- Support project scanning

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectConfig {
    pub name: String,
    pub path: PathBuf,
    pub pinned_versions: HashMap<String, String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivationScript {
    pub platform: Platform,
    pub content: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Windows,
    Unix,
}
```

### Service

```rust
pub struct ProjectService {
    ctx: Arc<AppContext>,
}

impl ProjectService {
    pub async fn create_project(&self, name: &str, path: &Path) -> Result<ProjectConfig>;
    pub async fn pin_version(&self, project_id: &str, package_id: &str, version: &str) -> Result<()>;
    pub async fn unpin_version(&self, project_id: &str, package_id: &str) -> Result<()>;
    pub async fn generate_activation_script(&self, project_id: &str) -> Result<ActivationScript>;
    pub async fn list_projects(&self) -> Result<Vec<ProjectConfig>>;
    pub async fn scan_project(&self, path: &Path) -> Result<ProjectConfig>;
}
```

### Activation Script Generation

```rust
pub fn generate_activation_script(config: &ProjectConfig, platform: Platform) -> String {
    match platform {
        Platform::Windows => generate_powershell_script(config),
        Platform::Unix => generate_bash_script(config),
    }
}

fn generate_powershell_script(config: &ProjectConfig) -> String {
    let mut script = String::new();
    script.push_str("# DevForge Activation Script\n");
    script.push_str("# Generated automatically - do not edit\n\n");
    
    for (package_id, version) in &config.pinned_versions {
        script.push_str(&format!(
            "# {} {}\n",
            package_id, version
        ));
        // Add PATH entries, env vars, etc.
    }
    
    script
}

fn generate_bash_script(config: &ProjectConfig) -> String {
    let mut script = String::new();
    script.push_str("#!/bin/bash\n");
    script.push_str("# DevForge Activation Script\n");
    script.push_str("# Generated automatically - do not edit\n\n");
    
    for (package_id, version) in &config.pinned_versions {
        script.push_str(&format!(
            "# {} {}\n",
            package_id, version
        ));
        // Add PATH entries, env vars, etc.
    }
    
    script
}
```

## Implementation Notes

### Original Reference
- `../shared/project.ts` - Project pinning
- `../electron/main/services/projects/` - Project service

### Key Improvements
1. Cross-platform scripts (PS + Bash)
2. Type-safe project config
3. Simpler generation (string templates)

### Cross-Platform Considerations
- Windows: PowerShell activation script
- Unix: Bash/Zsh activation script
- Path separators differ
- Environment variable syntax differs

### Phase 7 Implementation (2026-12-25)
- Actual types live in `src-tauri/src/types/project.rs`: `ProjectConfig { id, name, path, pinnedVersions: BTreeMap<String, String>, createdAt, updatedAt }`, `ActivationScript { platform: ScriptPlatform (Windows | Unix), content, path }`, plus `ProjectActivation` (both scripts + warnings + generatedAt), `ProjectSuggestion` and `ProjectScanResult`.
- `ProjectService` (`src-tauri/src/services/projects.rs`) stores projects in `<data_dir>/projects.json` (atomic writes, `.bak` on corrupt input) and takes `Arc<RegistryService>` + `Arc<Database>` instead of `Arc<AppContext>` (ADR-013). It exposes `list_projects`, `get_project`, `create_project(name, path)`, `delete_project(id)`, `pin_version(id, package_id, version)`, `unpin_version(id, package_id)`, `plan_requests(id)`, `preview_activation(id, install_root)` and `generate_scripts(id, install_root)`. The spec's `scan_project` returns `ProjectScanResult` (suggestions + detected files + notes) rather than a `ProjectConfig`, so the UI can show suggestions before creating a project.
- Activation scripts are written to `<project>/.devforge/activate.ps1` and `<project>/.devforge/activate.sh` and always generated as a pair. PATH entries come from catalogue environment path templates with `{install_dir}` expanded: active install directory when the pinned version matches, otherwise `<install_root>/<package_id>/<version>` for archive packages. Pins that cannot map to a versioned directory (WinGet/OfficialInstaller without a matching active installation, stale catalogue pins, not-yet-installed archive directories) are skipped with explicit warnings; scripts also check directory existence at runtime. PowerShell and Bash quoting is escaped; Unix entries use forward slashes and dedupe. Nothing global is modified.
- Scanning checks explicit version files (`.nvmrc`, `.node-version`, `.python-version`, `rust-toolchain(.toml)`, `.tool-versions`), manifest details (`go.mod` go directive, `pyproject.toml` `requires-python`) and presence hints (`package.json`, `deno.json(c)`, `bun.lock(b)`, `requirements.txt`/`setup.py`, `Cargo.toml`, `build.zig`, `Dockerfile`, `uv.lock`). Requested versions resolve exactly or by highest matching prefix; unmatched requests fall back to the latest catalogue version with a note.
- Tauri commands: `projects_list`, `project_get`, `project_scan`, `project_create`, `project_delete`, `project_pin_version`, `project_unpin_version`, `project_plan`, `project_activation_preview`, `project_generate_scripts`; `AppContext` logs project create/generate/remove activities.
- Projects page: project list + detail card, add-project dialog with **Scan folder** and selectable suggested pins, package/version picker with pin/unpin and installed-state badges, **Install pinned** via the shared `PlanDialog`, PowerShell/Bash preview with warnings, copy, and **Generate scripts**, plus remove confirmation.

## Status

- [x] Types defined
- [x] Project creation
- [x] Version pinning
- [x] Script generation (PS)
- [x] Script generation (Bash)
- [x] Project scanning
- [x] Tauri commands
- [x] Frontend integration
- [x] Tests written