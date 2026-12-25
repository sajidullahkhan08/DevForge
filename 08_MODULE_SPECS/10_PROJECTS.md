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

## Status

- [ ] Types defined
- [ ] Project creation
- [ ] Version pinning
- [ ] Script generation (PS)
- [ ] Script generation (Bash)
- [ ] Project scanning
- [ ] Tauri commands
- [ ] Frontend integration
- [ ] Tests written