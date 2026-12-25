# Module Spec: Registry

## Overview

The Registry module manages curated package definitions, including loading, validation, and querying.

## Requirements

- Load package definitions from JSON files
- Validate package definitions
- Support categories and subcategories
- Support version definitions
- Support dependency definitions
- Support detection specs
- Support environment specs
- Support verification specs

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: PackageCategory,
    pub icon: Option<String>,
    pub versions: Vec<RegistryVersion>,
    pub dependencies: Vec<DependencyDefinition>,
    pub detection: DetectionSpec,
    pub environment: Option<EnvironmentSpec>,
    pub verification: VerificationSpec,
    pub installation_method: InstallationMethod,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageCategory {
    Language,
    Runtime,
    Framework,
    Database,
    Compiler,
    BuildTool,
    DeveloperTool,
    Utility,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryVersion {
    pub version: String,
    pub is_default: bool,
    pub release_date: Option<String>,
    pub download_url: Option<String>,
    pub checksum: Option<String>,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyDefinition {
    pub package_id: String,
    pub kind: DependencyKind,
    pub version_constraint: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionSpec {
    pub commands: Vec<String>,
    pub paths: Vec<String>,
    pub registry_keys: Vec<String>,
    pub services: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentSpec {
    pub path_entries: Vec<String>,
    pub variables: Vec<EnvVariable>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvVariable {
    pub name: String,
    pub value: String,
    pub scope: EnvScope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationSpec {
    pub commands: Vec<VerificationCommand>,
    pub files: Vec<String>,
    pub registry_keys: Vec<String>,
    pub services: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationCommand {
    pub command: String,
    pub args: Vec<String>,
    pub expected_output: Option<String>,
    pub timeout_ms: u64,
}
```

### Service

```rust
pub struct RegistryService {
    packages: RwLock<Vec<PackageDefinition>>,
    index: RwLock<PackageIndex>,
}

impl RegistryService {
    pub fn new() -> Self;
    pub async fn load(&mut self, path: &Path) -> Result<()>;
    pub fn get(&self, id: &str) -> Option<PackageDefinition>;
    pub fn list(&self) -> Vec<PackageDefinition>;
    pub fn list_by_category(&self, category: PackageCategory) -> Vec<PackageDefinition>;
    pub fn search(&self, query: &str) -> Vec<PackageDefinition>;
    pub fn validate(&self, pkg: &PackageDefinition) -> Result<()>;
}
```

## Implementation Notes

### Original Reference
- `../shared/registry.ts` - Registry definitions
- `../packages/registry/` - Package definitions by category

### Key Improvements
1. Compile-time validation (serde + custom validators)
2. Simpler loading (JSON files, no complex parsing)
3. Better indexing (HashMap-based)
4. Cross-platform paths

### Package Definition Format

```json
{
  "id": "python",
  "name": "Python",
  "description": "Python programming language",
  "category": "Language",
  "versions": [
    {
      "version": "3.12.0",
      "is_default": true,
      "download_url": "https://...",
      "checksum": "sha256:...",
      "size_bytes": 25000000
    }
  ],
  "dependencies": [],
  "detection": {
    "commands": ["python --version"],
    "paths": ["C:\\Python312\\python.exe"],
    "registry_keys": ["HKLM\\Software\\Python\\PythonCore\\3.12"],
    "services": []
  },
  "environment": {
    "path_entries": ["C:\\Python312", "C:\\Python312\\Scripts"],
    "variables": []
  },
  "verification": {
    "commands": [
      {
        "command": "python",
        "args": ["--version"],
        "expected_output": "Python 3.12",
        "timeout_ms": 5000
      }
    ],
    "files": ["C:\\Python312\\python.exe"],
    "registry_keys": [],
    "services": []
  },
  "installation_method": "WinGet",
  "tags": ["language", "python", "scripting"]
}
```

## Status

- [ ] Types defined
- [ ] JSON loading
- [ ] Validation
- [ ] Indexing
- [ ] Querying
- [ ] Tauri commands
- [ ] Tests written