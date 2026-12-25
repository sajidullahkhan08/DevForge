//! Project pinning service: persistent project records, per-project version
//! pins, activation script generation (PowerShell + Bash) and project folder
//! scanning for known toolchain files.
//!
//! Projects are stored in `<data_dir>/projects.json`. Activation scripts are
//! written to `<project>/.devforge/activate.ps1` and
//! `<project>/.devforge/activate.sh`. Scripts only affect the current shell
//! session: pinned directories are prepended to `PATH` and pinned variables are
//! exported. Nothing global is modified.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::services::RegistryService;
use crate::storage::Database;
use crate::types::{
    ActivationScript, EnvironmentSpec, InstallRequest, Installation, InstallationMethod, OsFamily,
    PackageDefinition, PackageId, ProjectActivation, ProjectConfig, ProjectScanResult,
    ProjectSuggestion, RegistryVersion, ScriptPlatform,
};
use crate::utils::path::{expand_template, path_key, resolve_path};
use crate::utils::version::{compare_versions, versions_equal};

const STORE_VERSION: u32 = 1;
const SCRIPT_DIR: &str = ".devforge";
const POWERSHELL_SCRIPT: &str = "activate.ps1";
const BASH_SCRIPT: &str = "activate.sh";

#[derive(Debug, Serialize, Deserialize)]
struct ProjectStoreFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    projects: Vec<ProjectConfig>,
}

/// Manages project records and activation script generation.
pub struct ProjectService {
    store_path: PathBuf,
    projects: RwLock<Vec<ProjectConfig>>,
    registry: Arc<RegistryService>,
    db: Arc<Database>,
}

impl ProjectService {
    /// Create a service backed by `<data_dir>/projects.json`.
    ///
    /// A missing file is treated as an empty project list; corrupt files are
    /// backed up as `projects.json.bak` and replaced with an empty list.
    pub fn new(data_dir: &Path, registry: Arc<RegistryService>, db: Arc<Database>) -> Self {
        let store_path = data_dir.join("projects.json");
        let projects = match std::fs::read_to_string(&store_path) {
            Ok(raw) => match serde_json::from_str::<ProjectStoreFile>(&raw) {
                Ok(mut file) => {
                    file.projects.sort_by_key(|p| p.id.clone());
                    file.projects
                }
                Err(err) => {
                    tracing::warn!("invalid projects.json ({err}); backing up and starting empty");
                    let _ = std::fs::copy(&store_path, data_dir.join("projects.json.bak"));
                    Vec::new()
                }
            },
            Err(_) => Vec::new(),
        };
        Self {
            store_path,
            projects: RwLock::new(projects),
            registry,
            db,
        }
    }

    pub fn store_path(&self) -> &Path {
        &self.store_path
    }

    // ---------------------------------------------------------------------
    // CRUD
    // ---------------------------------------------------------------------

    /// List all projects sorted by name.
    pub fn list_projects(&self) -> Result<Vec<ProjectConfig>> {
        let projects = self
            .projects
            .read()
            .map_err(|_| AppError::Other("projects lock poisoned".into()))?
            .clone();
        Ok(sorted_projects(projects))
    }

    pub fn get_project(&self, id: &str) -> Result<ProjectConfig> {
        self.lock_read()?
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("project '{id}' not found")))
    }

    /// Create a project for an existing directory.
    ///
    /// `name` is trimmed; an empty name defaults to the directory's final
    /// component. The path is canonicalised so duplicate projects (including
    /// different spellings of the same directory) are rejected.
    pub fn create_project(&self, name: &str, path: &Path) -> Result<ProjectConfig> {
        let absolute = canonical_project_dir(path)?;
        let derived = absolute
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| absolute.to_string_lossy().to_string());
        let name = if name.trim().is_empty() {
            validate_name(&derived)?
        } else {
            validate_name(name)?
        };
        let key = path_key(&absolute.to_string_lossy());
        {
            let projects = self.lock_read()?;
            if let Some(existing) = projects
                .iter()
                .find(|p| path_key(&p.path.to_string_lossy()) == key)
            {
                return Err(AppError::Validation(format!(
                    "a project for this path already exists: {} ({})",
                    existing.name,
                    existing.path.display()
                )));
            }
        }
        let now = Utc::now();
        let project = ProjectConfig {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            path: absolute,
            pinned_versions: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        };
        {
            let mut projects = self.lock_write()?;
            projects.push(project.clone());
        }
        self.save()?;
        Ok(project)
    }

    /// Delete a project record. Generated scripts remain on disk.
    pub fn delete_project(&self, id: &str) -> Result<()> {
        {
            let mut projects = self.lock_write()?;
            let before = projects.len();
            projects.retain(|p| p.id != id);
            if projects.len() == before {
                return Err(AppError::NotFound(format!("project '{id}' not found")));
            }
        }
        self.save()
    }

    // ---------------------------------------------------------------------
    // Pinning
    // ---------------------------------------------------------------------

    /// Pin (or re-pin, to switch versions) a catalogue package version.
    pub fn pin_version(&self, id: &str, package_id: &str, version: &str) -> Result<ProjectConfig> {
        let package_id = PackageId::new(package_id)?;
        let pkg = self.registry.get(package_id.as_str()).ok_or_else(|| {
            AppError::NotFound(format!(
                "package '{package_id}' was not found in the catalogue"
            ))
        })?;
        let requested = version.trim();
        if requested.is_empty() {
            return Err(AppError::Validation("version cannot be empty".into()));
        }
        let resolved = pkg.version(requested).ok_or_else(|| {
            let available = pkg
                .versions
                .iter()
                .map(|v| v.version.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            AppError::Validation(format!(
                "version '{requested}' is not available for package '{}' (available: {available})",
                pkg.id
            ))
        })?;
        self.update_project(id, |project| {
            project
                .pinned_versions
                .insert(package_id.into_string(), resolved.version.clone());
        })
    }

    /// Remove a pin. Unpinning a package that is not pinned is a no-op.
    pub fn unpin_version(&self, id: &str, package_id: &str) -> Result<ProjectConfig> {
        let package_id = PackageId::new(package_id)?;
        self.update_project(id, |project| {
            project.pinned_versions.remove(package_id.as_str());
        })
    }

    fn update_project(
        &self,
        id: &str,
        mutate: impl FnOnce(&mut ProjectConfig),
    ) -> Result<ProjectConfig> {
        let updated = {
            let mut projects = self.lock_write()?;
            let project = projects
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or_else(|| AppError::NotFound(format!("project '{id}' not found")))?;
            mutate(project);
            project.updated_at = Utc::now();
            project.clone()
        };
        self.save()?;
        Ok(updated)
    }

    // ---------------------------------------------------------------------
    // Activation scripts
    // ---------------------------------------------------------------------

    /// Build activation script contents without touching the filesystem.
    pub fn preview_activation(&self, id: &str, install_root: &Path) -> Result<ProjectActivation> {
        let project = self.get_project(id)?;
        let data = self.build_script_data(&project, install_root)?;
        Ok(build_activation(&project, data))
    }

    /// Write `.devforge/activate.ps1` and `.devforge/activate.sh` into the
    /// project directory and return their contents.
    pub fn generate_scripts(&self, id: &str, install_root: &Path) -> Result<ProjectActivation> {
        let activation = self.preview_activation(id, install_root)?;
        let project = self.get_project(id)?;
        let script_dir = project.path.join(SCRIPT_DIR);
        std::fs::create_dir_all(&script_dir).map_err(|err| {
            AppError::Validation(format!(
                "could not create '{}': {err}",
                script_dir.display()
            ))
        })?;
        for script in &activation.scripts {
            std::fs::write(&script.path, &script.content).map_err(|err| {
                AppError::Validation(format!(
                    "could not write '{}': {err}",
                    script.path.display()
                ))
            })?;
            #[cfg(unix)]
            if script.platform == ScriptPlatform::Unix {
                use std::os::unix::fs::PermissionsExt;
                let _ =
                    std::fs::set_permissions(&script.path, std::fs::Permissions::from_mode(0o755));
            }
        }
        Ok(activation)
    }

    /// Plan requests for installing every pinned package at its pinned version.
    pub fn plan_requests(&self, id: &str) -> Result<Vec<InstallRequest>> {
        let project = self.get_project(id)?;
        project
            .pinned_versions
            .iter()
            .map(|(package_id, version)| {
                Ok(InstallRequest {
                    package_id: PackageId::new(package_id.clone())?,
                    version: Some(version.clone()),
                })
            })
            .collect()
    }

    fn build_script_data(
        &self,
        project: &ProjectConfig,
        install_root: &Path,
    ) -> Result<ScriptData> {
        let active: HashMap<String, Installation> = self
            .db
            .list_installations(true)?
            .into_iter()
            .map(|inst| (inst.package_id.to_string(), inst))
            .collect();
        let mut data = ScriptData::default();
        let mut seen_ps: HashSet<String> = HashSet::new();
        let mut seen_bash: HashSet<String> = HashSet::new();
        let mut variables: BTreeMap<String, String> = BTreeMap::new();

        for (package_id, pinned_version) in &project.pinned_versions {
            let Some(pkg) = self.registry.get(package_id) else {
                data.warnings.push(format!(
                    "{package_id} is not in the catalogue — pin skipped"
                ));
                continue;
            };
            if pkg.version(pinned_version).is_none() {
                data.warnings.push(format!(
                    "{package_id} {pinned_version} is not available in the catalogue — pin skipped"
                ));
                continue;
            }

            let active_inst = active.get(package_id);
            let mut dir_problem: Option<String> = None;
            let dir: Option<PathBuf> = match active_inst {
                Some(inst) if versions_equal(&inst.version, pinned_version) => {
                    match inst.install_dir.as_deref().filter(|d| !d.trim().is_empty()) {
                        Some(dir) => Some(PathBuf::from(dir)),
                        None => {
                            dir_problem = Some(format!(
                                "{package_id} {pinned_version} is installed but DevForge does not know its directory — PATH entry skipped"
                            ));
                            None
                        }
                    }
                }
                _ => match pkg.installation_method {
                    InstallationMethod::Archive => {
                        Some(install_root.join(package_id).join(pinned_version))
                    }
                    method => {
                        let installed = active_inst.map(|inst| inst.version.as_str());
                        dir_problem = Some(match installed {
                            Some(other) => format!(
                                "{package_id} {pinned_version} uses {} (not versioned directories) and v{other} is the active installation — PATH entry skipped",
                                method.label()
                            ),
                            None => format!(
                                "{package_id} {pinned_version} uses {} (not versioned directories) and is not installed — PATH entry skipped",
                                method.label()
                            ),
                        });
                        None
                    }
                },
            };
            let Some(dir) = dir else {
                if let Some(message) = dir_problem {
                    data.warnings.push(message);
                }
                continue;
            };
            if !dir.exists() {
                data.warnings.push(format!(
                    "{package_id} {pinned_version} is not installed yet at {} — the script will skip its PATH entries until it is installed",
                    dir.display()
                ));
            }

            for entry in path_templates(pkg.environment.as_ref(), pkg.installation_method, false) {
                let expanded = resolve_path(&entry, &dir).to_string_lossy().to_string();
                if !expanded.trim().is_empty() && seen_ps.insert(path_key(&expanded)) {
                    data.ps_entries.push(expanded);
                }
            }
            for entry in path_templates(pkg.environment.as_ref(), pkg.installation_method, true) {
                let expanded = expand_template(&entry, &dir).replace('\\', "/");
                if !expanded.trim().is_empty() && seen_bash.insert(expanded.clone()) {
                    data.bash_entries.push(expanded);
                }
            }

            if let Some(spec) = &pkg.environment {
                for var in &spec.variables {
                    if !is_valid_env_name(&var.name) {
                        data.warnings.push(format!(
                            "{package_id} declares an invalid environment variable name '{}' — skipped",
                            var.name
                        ));
                        continue;
                    }
                    let value = expand_template(&var.value, &dir);
                    variables.insert(var.name.clone(), value);
                }
            }
        }

        data.variables = variables.into_iter().collect();
        Ok(data)
    }

    // ---------------------------------------------------------------------
    // Scanning
    // ---------------------------------------------------------------------

    /// Inspect a project directory for known toolchain pins and manifest files.
    pub fn scan(&self, path: &Path) -> Result<ProjectScanResult> {
        let absolute = canonical_project_dir(path)?;
        let name = absolute
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| absolute.to_string_lossy().to_string());
        let mut scan = ScanState::default();

        // Explicit version pin files first so they win over presence hints.
        if let Some(requested) = scan_version_file(&absolute.join(".nvmrc")) {
            scan.detected_files.push(".nvmrc".into());
            self.push_suggestion(
                &mut scan,
                "nodejs",
                &requested,
                ".nvmrc",
                "Node.js version requested in .nvmrc",
            );
        }
        if let Some(requested) = scan_version_file(&absolute.join(".node-version")) {
            scan.detected_files.push(".node-version".into());
            self.push_suggestion(
                &mut scan,
                "nodejs",
                &requested,
                ".node-version",
                "Node.js version requested in .node-version",
            );
        }
        if let Some(requested) = scan_version_file(&absolute.join(".python-version")) {
            scan.detected_files.push(".python-version".into());
            self.push_suggestion(
                &mut scan,
                "python",
                &requested,
                ".python-version",
                "Python version requested in .python-version",
            );
        }
        if let Some(requested) = scan_rust_toolchain_toml(&absolute.join("rust-toolchain.toml")) {
            scan.detected_files.push("rust-toolchain.toml".into());
            self.push_suggestion(
                &mut scan,
                "rust",
                &requested,
                "rust-toolchain.toml",
                "Rust toolchain channel requested in rust-toolchain.toml",
            );
        } else if let Some(requested) = scan_version_file(&absolute.join("rust-toolchain")) {
            scan.detected_files.push("rust-toolchain".into());
            self.push_suggestion(
                &mut scan,
                "rust",
                &requested,
                "rust-toolchain",
                "Rust toolchain channel requested in rust-toolchain",
            );
        }

        // asdf / mise compatible `.tool-versions`.
        if let Ok(content) = std::fs::read_to_string(absolute.join(".tool-versions")) {
            let mut found_any = false;
            for (index, line) in content.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let mut parts = line.split_whitespace();
                let Some(tool) = parts.next() else { continue };
                let Some(version) = parts.next() else {
                    continue;
                };
                let lower_tool = tool.to_ascii_lowercase();
                let package_id = match lower_tool.as_str() {
                    "nodejs" | "node" => "nodejs",
                    "python" => "python",
                    "golang" | "go" => "go",
                    "rust" | "rustup" => "rust",
                    "bun" => "bun",
                    "deno" => "deno",
                    "zig" => "zig",
                    other => other,
                };
                found_any = true;
                self.push_suggestion(
                    &mut scan,
                    package_id,
                    version,
                    &format!(".tool-versions:{}", index + 1),
                    &format!("Version requested for {tool} in .tool-versions"),
                );
            }
            if found_any {
                scan.detected_files.push(".tool-versions".into());
            }
        }

        // go.mod: the `go` directive carries the language version.
        if let Ok(content) = std::fs::read_to_string(absolute.join("go.mod")) {
            let requested = content
                .lines()
                .map(str::trim)
                .find_map(|line| line.strip_prefix("go "))
                .map(|v| v.split_whitespace().next().unwrap_or("").to_string())
                .filter(|v| !v.is_empty());
            scan.detected_files.push("go.mod".into());
            self.push_suggestion(
                &mut scan,
                "go",
                requested.as_deref().unwrap_or(""),
                "go.mod",
                "Go version requested by the go directive in go.mod",
            );
        }

        // pyproject.toml may carry requires-python.
        if let Ok(content) = std::fs::read_to_string(absolute.join("pyproject.toml")) {
            let requested = content
                .lines()
                .map(str::trim)
                .find(|line| line.starts_with("requires-python"))
                .and_then(|line| line.split_once('=').map(|(_, value)| value))
                .and_then(extract_numeric_version)
                .unwrap_or_default();
            scan.detected_files.push("pyproject.toml".into());
            self.push_suggestion(
                &mut scan,
                "python",
                &requested,
                "pyproject.toml",
                "Python project detected via pyproject.toml",
            );
        }

        // Presence-only hints. `push_suggestion` ignores packages already seen.
        let manifest_hints: [(&[&str], &str); 8] = [
            (&["package.json"], "nodejs"),
            (&["deno.json", "deno.jsonc"], "deno"),
            (&["bun.lockb", "bun.lock"], "bun"),
            (&["requirements.txt", "setup.py"], "python"),
            (&["Cargo.toml"], "rust"),
            (&["build.zig", "build.zig.zon"], "zig"),
            (
                &["Dockerfile", "docker-compose.yml", "compose.yaml"],
                "docker",
            ),
            (&["uv.lock"], "uv"),
        ];
        for (files, package_id) in manifest_hints {
            if let Some(found) = files.iter().find(|name| absolute.join(name).is_file()) {
                scan.detected_files.push((*found).to_string());
                let reason = format!(
                    "{} detected via {}",
                    self.registry
                        .get(package_id)
                        .map(|p| p.name)
                        .unwrap_or_else(|| package_id.to_string()),
                    found
                );
                self.push_suggestion(&mut scan, package_id, "", found, &reason);
            }
        }

        if scan.suggestions.is_empty() {
            scan.notes.push(
                "No known toolchain files were found. You can still create the project and pin versions manually."
                    .into(),
            );
        }
        scan.detected_files.sort();
        scan.detected_files.dedup();
        Ok(ProjectScanResult {
            path: absolute,
            name,
            suggestions: scan.suggestions,
            detected_files: scan.detected_files,
            notes: scan.notes,
        })
    }

    fn push_suggestion(
        &self,
        scan: &mut ScanState,
        package_id: &str,
        requested: &str,
        source: &str,
        reason: &str,
    ) {
        if scan.seen.contains(package_id) {
            return;
        }
        let Some(pkg) = self.registry.get(package_id) else {
            scan.notes.push(format!(
                "Detected {source} but package '{package_id}' is not in the current catalogue"
            ));
            return;
        };
        scan.seen.insert(package_id.to_string());
        let requested = normalize_requested_version(requested);
        let resolved_version = resolve_catalogue_version(&pkg, &requested);
        let latest_version = pkg.default_version().map(|v| v.version.clone());
        if !requested.is_empty() && resolved_version.is_none() {
            scan.notes.push(format!(
                "{source} requests {package_id} {requested}, which is not in the current catalogue{}",
                latest_version
                    .as_deref()
                    .map(|v| format!(" (latest: v{v})"))
                    .unwrap_or_default()
            ));
        }
        scan.suggestions.push(ProjectSuggestion {
            package_id: pkg.id.to_string(),
            package_name: pkg.name.clone(),
            requested_version: requested,
            resolved_version,
            latest_version,
            source: source.to_string(),
            reason: reason.to_string(),
        });
    }

    // ---------------------------------------------------------------------
    // Persistence helpers
    // ---------------------------------------------------------------------

    fn lock_read(&self) -> Result<std::sync::RwLockReadGuard<'_, Vec<ProjectConfig>>> {
        self.projects
            .read()
            .map_err(|_| AppError::Other("projects lock poisoned".into()))
    }

    fn lock_write(&self) -> Result<std::sync::RwLockWriteGuard<'_, Vec<ProjectConfig>>> {
        self.projects
            .write()
            .map_err(|_| AppError::Other("projects lock poisoned".into()))
    }

    fn save(&self) -> Result<()> {
        let projects = self.lock_read()?.clone();
        let file = ProjectStoreFile {
            version: STORE_VERSION,
            projects,
        };
        if let Some(parent) = self.store_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&file)?;
        let tmp = self.store_path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &self.store_path)?;
        Ok(())
    }
}

// -------------------------------------------------------------------------
// Script rendering
// -------------------------------------------------------------------------

#[derive(Debug, Default)]
struct ScriptData {
    ps_entries: Vec<String>,
    bash_entries: Vec<String>,
    variables: Vec<(String, String)>,
    warnings: Vec<String>,
}

#[derive(Debug, Default)]
struct ScanState {
    suggestions: Vec<ProjectSuggestion>,
    detected_files: Vec<String>,
    notes: Vec<String>,
    seen: HashSet<String>,
}

fn sorted_projects(mut projects: Vec<ProjectConfig>) -> Vec<ProjectConfig> {
    projects.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    projects
}

fn build_activation(project: &ProjectConfig, data: ScriptData) -> ProjectActivation {
    let root = project.path.join(SCRIPT_DIR);
    let generated_at = Utc::now();
    ProjectActivation {
        project_id: project.id.clone(),
        scripts: vec![
            ActivationScript {
                platform: ScriptPlatform::Windows,
                content: powershell_script(project, &data, generated_at),
                path: root.join(POWERSHELL_SCRIPT),
            },
            ActivationScript {
                platform: ScriptPlatform::Unix,
                content: bash_script(project, &data, generated_at),
                path: root.join(BASH_SCRIPT),
            },
        ],
        warnings: data.warnings,
        generated_at,
    }
}

fn path_templates(
    spec: Option<&EnvironmentSpec>,
    method: InstallationMethod,
    unix: bool,
) -> Vec<String> {
    let templates: Vec<String> = match (spec, unix) {
        (Some(spec), false) => spec.path_entries.clone(),
        (Some(spec), true) => spec.path_entries_for(OsFamily::Linux).to_vec(),
        (None, _) => Vec::new(),
    };
    if templates.is_empty() && method == InstallationMethod::Archive {
        return vec!["{install_dir}".to_string()];
    }
    templates
}

fn sanitize_comment(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn escape_powershell(value: &str) -> String {
    value.replace('\'', "''")
}

fn escape_bash(value: &str) -> String {
    value.replace('\'', "'\\''")
}

fn powershell_script(
    project: &ProjectConfig,
    data: &ScriptData,
    generated_at: DateTime<Utc>,
) -> String {
    let mut out = String::new();
    out.push_str("# DevForge Activation Script\n");
    out.push_str("# Generated automatically - do not edit\n");
    out.push_str(&format!("# Project: {}\n", sanitize_comment(&project.name)));
    out.push_str(&format!(
        "# Generated: {}\n",
        generated_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    ));
    out.push_str("#\n");
    out.push_str("# Activate this project's pinned toolchain in the current PowerShell session:\n");
    out.push_str("#   . .\\.devforge\\activate.ps1\n");
    out.push_str("# Pinned tools are prepended to PATH; nothing is changed permanently.\n\n");

    if data.ps_entries.is_empty() {
        out.push_str("# No PATH entries are pinned.\n");
    } else {
        out.push_str("$DevForgeEntries = @(\n");
        for entry in &data.ps_entries {
            out.push_str(&format!("    '{}'\n", escape_powershell(entry)));
        }
        out.push_str(")\n");
        out.push_str("foreach ($DevForgeEntry in $DevForgeEntries) {\n");
        out.push_str("    if (Test-Path -LiteralPath $DevForgeEntry) {\n");
        out.push_str("        $env:PATH = \"$DevForgeEntry;$env:PATH\"\n");
        out.push_str("    } else {\n");
        out.push_str("        Write-Warning \"DevForge: pinned path not found: $DevForgeEntry\"\n");
        out.push_str("    }\n");
        out.push_str("}\n");
        out.push_str(
            "Remove-Variable -Name DevForgeEntries, DevForgeEntry -ErrorAction SilentlyContinue\n",
        );
    }
    out.push('\n');

    if data.variables.is_empty() {
        out.push_str("# No environment variables are pinned.\n");
    } else {
        out.push_str("# Environment variables\n");
        for (name, value) in &data.variables {
            out.push_str(&format!("$env:{} = '{}'\n", name, escape_powershell(value)));
        }
    }
    out
}

fn bash_script(project: &ProjectConfig, data: &ScriptData, generated_at: DateTime<Utc>) -> String {
    let mut out = String::new();
    out.push_str("#!/usr/bin/env bash\n");
    out.push_str("# DevForge Activation Script\n");
    out.push_str("# Generated automatically - do not edit\n");
    out.push_str(&format!("# Project: {}\n", sanitize_comment(&project.name)));
    out.push_str(&format!(
        "# Generated: {}\n",
        generated_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    ));
    out.push_str("#\n");
    out.push_str("# Activate this project's pinned toolchain in the current shell:\n");
    out.push_str("#   source .devforge/activate.sh\n");
    out.push_str("# Pinned tools are prepended to PATH; nothing is changed permanently.\n\n");

    if data.bash_entries.is_empty() {
        out.push_str("# No PATH entries are pinned.\n");
    } else {
        out.push_str("_devforge_entries=(\n");
        for entry in &data.bash_entries {
            out.push_str(&format!("    '{}'\n", escape_bash(entry)));
        }
        out.push_str(")\n");
        out.push_str("for _devforge_entry in \"${_devforge_entries[@]}\"; do\n");
        out.push_str("    if [ -d \"$_devforge_entry\" ]; then\n");
        out.push_str("        case \":$PATH:\" in\n");
        out.push_str("            *\":$_devforge_entry:\"*) ;;\n");
        out.push_str("            *) PATH=\"$_devforge_entry:$PATH\" ;;\n");
        out.push_str("        esac\n");
        out.push_str("    else\n");
        out.push_str("        echo \"DevForge: pinned path not found: $_devforge_entry\" >&2\n");
        out.push_str("    fi\n");
        out.push_str("done\n");
        out.push_str("unset _devforge_entries _devforge_entry\n");
        out.push_str("export PATH\n");
    }
    out.push('\n');

    if data.variables.is_empty() {
        out.push_str("# No environment variables are pinned.\n");
    } else {
        out.push_str("# Environment variables\n");
        for (name, value) in &data.variables {
            out.push_str(&format!("export {}='{}'\n", name, escape_bash(value)));
        }
    }
    out
}

// -------------------------------------------------------------------------
// Scanning helpers
// -------------------------------------------------------------------------

fn scan_version_file(path: &Path) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    let line = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))?;
    let token = line.split_whitespace().next()?;
    Some(token.to_string())
}

fn scan_rust_toolchain_toml(path: &Path) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    for line in content.lines().map(str::trim) {
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "channel" {
            let value = value.trim().trim_matches(['"', '\'']).trim();
            return Some(value.to_string());
        }
    }
    // A malformed or channel-less rust-toolchain.toml still means Rust is used.
    Some(String::new())
}

fn extract_numeric_version(text: &str) -> Option<String> {
    let mut current = String::new();
    let mut found: Vec<String> = Vec::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            current.push(ch);
        } else {
            if current.chars().any(|c| c.is_ascii_digit()) {
                found.push(current.clone());
            }
            current.clear();
        }
    }
    if current.chars().any(|c| c.is_ascii_digit()) {
        found.push(current);
    }
    found.into_iter().next().map(|v| {
        let trimmed = v.trim_matches('.');
        trimmed.to_string()
    })
}

/// Normalise a version token from project files: first token, strip a leading
/// `v`, and drop non-numeric values like `system` or `lts/*` (treated as
/// "any version", i.e. the catalogue default).
fn normalize_requested_version(raw: &str) -> String {
    let token = raw
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches('v')
        .trim();
    if token.chars().any(|c| c.is_ascii_digit()) {
        token.to_string()
    } else {
        String::new()
    }
}

fn resolve_catalogue_version(pkg: &PackageDefinition, requested: &str) -> Option<String> {
    if requested.is_empty() {
        return pkg.default_version().map(|v| v.version.clone());
    }
    if let Some(version) = pkg.version(requested) {
        return Some(version.version.clone());
    }
    let prefix = format!("{requested}.");
    let mut candidates: Vec<&RegistryVersion> = pkg
        .versions
        .iter()
        .filter(|v| v.version.trim_start_matches('v').starts_with(&prefix))
        .collect();
    candidates.sort_by(|a, b| compare_versions(&a.version, &b.version));
    candidates.last().map(|v| v.version.clone())
}

fn is_valid_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn validate_name(raw: &str) -> Result<String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(AppError::Validation("project name cannot be empty".into()));
    }
    if name.chars().count() > 120 {
        return Err(AppError::Validation(
            "project name must be 120 characters or fewer".into(),
        ));
    }
    if name.chars().any(|c| c.is_control()) {
        return Err(AppError::Validation(
            "project name cannot contain control characters".into(),
        ));
    }
    Ok(name.to_string())
}

#[cfg(windows)]
fn strip_verbatim(path: PathBuf) -> PathBuf {
    let raw = path.to_string_lossy().to_string();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

#[cfg(not(windows))]
fn strip_verbatim(path: PathBuf) -> PathBuf {
    path
}

fn canonical_project_dir(path: &Path) -> Result<PathBuf> {
    let canonical = std::fs::canonicalize(path).map_err(|err| {
        AppError::Validation(format!(
            "project path '{}' is not accessible: {err}",
            path.display()
        ))
    })?;
    let canonical = strip_verbatim(canonical);
    if !canonical.is_dir() {
        return Err(AppError::Validation(format!(
            "project path '{}' is not a directory",
            path.display()
        )));
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::PackageCategory;

    fn setup() -> (tempfile::TempDir, ProjectService) {
        let dir = tempfile::tempdir().unwrap();
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let service = ProjectService::new(dir.path(), registry, db);
        (dir, service)
    }

    fn project_dir(root: &tempfile::TempDir, name: &str) -> PathBuf {
        let path = root.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn create_list_reload_and_delete_projects() {
        let (dir, service) = setup();
        let path = project_dir(&dir, "My App");

        let created = service.create_project("  ", &path).unwrap();
        assert_eq!(created.name, "My App");
        assert!(created.pinned_versions.is_empty());
        assert_eq!(
            created.path,
            strip_verbatim(std::fs::canonicalize(&path).unwrap())
        );
        assert!(dir.path().join("projects.json").exists());

        // Same directory (different spelling) is rejected.
        let err = service.create_project("Dup", &path).unwrap_err();
        assert!(matches!(err, AppError::Validation(_)), "{err}");
        assert!(err.to_string().contains("already exists"));

        let named = service
            .create_project("  Second Project  ", &project_dir(&dir, "second"))
            .unwrap();
        assert_eq!(named.name, "Second Project");

        // Listing is sorted by name.
        let names: Vec<String> = service
            .list_projects()
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, vec!["My App", "Second Project"]);

        // Persisted across service reloads.
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let reloaded = ProjectService::new(dir.path(), registry, db);
        assert_eq!(reloaded.list_projects().unwrap().len(), 2);
        assert_eq!(
            reloaded.get_project(&named.id).unwrap().name,
            "Second Project"
        );

        // Missing paths and files are rejected.
        assert!(service
            .create_project("Missing", &dir.path().join("nope"))
            .is_err());
        let file = dir.path().join("file.txt");
        std::fs::write(&file, "x").unwrap();
        assert!(service.create_project("File", &file).is_err());

        service.delete_project(&created.id).unwrap();
        assert!(service.get_project(&created.id).is_err());
        assert!(service.delete_project(&created.id).is_err());
        assert_eq!(service.list_projects().unwrap().len(), 1);
    }

    #[test]
    fn corrupt_store_is_backed_up_and_starts_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("projects.json"), "{ not json").unwrap();
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let service = ProjectService::new(dir.path(), registry, db);
        assert!(service.list_projects().unwrap().is_empty());
        assert!(dir.path().join("projects.json.bak").exists());
    }

    #[test]
    fn pin_and_unpin_validate_package_and_version() {
        let (dir, service) = setup();
        let project = service
            .create_project("Pins", &project_dir(&dir, "pins"))
            .unwrap();

        // Unknown package / project / version fail.
        assert!(matches!(
            service.pin_version(&project.id, "not-a-package", "1.0.0"),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            service.pin_version("missing", "ripgrep", "16.0.0"),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            service.pin_version(&project.id, "ripgrep", "0.0.1"),
            Err(AppError::Validation(_))
        ));
        assert!(service.pin_version(&project.id, "bad id", "1.0.0").is_err());

        let pinned = service
            .pin_version(&project.id, "RipGrep", "v16.0.0")
            .unwrap();
        assert_eq!(
            pinned.pinned_versions.get("ripgrep").map(String::as_str),
            Some("16.0.0")
        );

        // Re-pinning switches the version (same as version switching).
        let pinned = service.pin_version(&project.id, "fd", "10.5.2").unwrap();
        assert_eq!(pinned.pinned_versions.len(), 2);
        assert!(pinned.updated_at >= pinned.created_at);

        let unpinned = service.unpin_version(&project.id, "ripgrep").unwrap();
        assert!(!unpinned.pinned_versions.contains_key("ripgrep"));
        assert_eq!(unpinned.pinned_versions.len(), 1);
        // Idempotent unpin.
        service.unpin_version(&project.id, "ripgrep").unwrap();

        // Persisted pins reload.
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let reloaded = ProjectService::new(dir.path(), registry, db);
        assert_eq!(
            reloaded
                .get_project(&project.id)
                .unwrap()
                .pinned_versions
                .get("fd")
                .map(String::as_str),
            Some("10.5.2")
        );
    }

    #[test]
    fn plan_requests_use_pinned_versions() {
        let (dir, service) = setup();
        let project = service
            .create_project("Plan", &project_dir(&dir, "plan"))
            .unwrap();
        assert!(service.plan_requests(&project.id).unwrap().is_empty());
        service
            .pin_version(&project.id, "ripgrep", "16.0.0")
            .unwrap();
        service
            .pin_version(&project.id, "nodejs", "26.15.1")
            .unwrap();
        let requests = service.plan_requests(&project.id).unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|r| r.version.is_some()));
        assert!(requests
            .iter()
            .any(|r| r.package_id.as_str() == "ripgrep" && r.version.as_deref() == Some("16.0.0")));
    }

    #[test]
    fn preview_activation_contains_pinned_paths_and_warnings() {
        let (dir, service) = setup();
        let root = dir.path().join("tools");
        let project = service
            .create_project("Demo", &project_dir(&dir, "demo"))
            .unwrap();
        service
            .pin_version(&project.id, "ripgrep", "16.0.0")
            .unwrap();
        service.pin_version(&project.id, "go", "1.27.5").unwrap();

        let activation = service.preview_activation(&project.id, &root).unwrap();
        assert_eq!(activation.project_id, project.id);
        assert_eq!(activation.scripts.len(), 2);
        let ps = activation
            .scripts
            .iter()
            .find(|s| s.platform == ScriptPlatform::Windows)
            .unwrap();
        let bash = activation
            .scripts
            .iter()
            .find(|s| s.platform == ScriptPlatform::Unix)
            .unwrap();
        assert_eq!(ps.path, project.path.join(".devforge").join("activate.ps1"));
        assert_eq!(
            bash.path,
            project.path.join(".devforge").join("activate.sh")
        );

        let rg_dir = root.join("ripgrep").join("16.0.0");
        assert!(!rg_dir.exists(), "preview must not create directories");
        assert!(ps.content.contains("# Project: Demo"));
        assert!(ps.content.contains(&rg_dir.to_string_lossy().to_string()));
        assert!(ps.content.contains(
            &root
                .join("go")
                .join("1.27.5")
                .join("bin")
                .to_string_lossy()
                .to_string()
        ));
        assert!(ps.content.contains("Test-Path -LiteralPath"));
        assert!(ps.content.contains("$env:PATH"));
        assert!(
            !bash.content.contains('\\'),
            "bash script uses forward slashes"
        );
        assert!(bash.content.contains("export PATH"));
        assert!(bash.content.contains(&format!(
            "{}/ripgrep/16.0.0",
            root.to_string_lossy().replace('\\', "/")
        )));
        // Nothing is installed yet, so both pins warn.
        assert_eq!(activation.warnings.len(), 2);
        assert!(activation
            .warnings
            .iter()
            .all(|w| w.contains("not installed yet")));
        assert!(!project.path.join(".devforge").exists());
    }

    #[test]
    fn generate_scripts_writes_both_files_and_reports_missing_pin_targets() {
        let (dir, service) = setup();
        let root = project_dir(&dir, "tools");
        let project = service
            .create_project("Writer", &project_dir(&dir, "writer"))
            .unwrap();
        service
            .pin_version(&project.id, "ripgrep", "16.0.0")
            .unwrap();
        // Unknown package ids cannot be pinned through the API; simulate a
        // stale pin entry written by an older catalogue.
        service
            .update_project(&project.id, |p| {
                p.pinned_versions.insert("ghost".into(), "1.0.0".into());
            })
            .unwrap();

        // Create the install directory so no "not installed" warning appears.
        std::fs::create_dir_all(root.join("ripgrep").join("16.0.0")).unwrap();
        let activation = service.generate_scripts(&project.id, &root).unwrap();
        assert_eq!(activation.scripts.len(), 2);
        for script in &activation.scripts {
            assert!(script.path.exists());
            assert_eq!(
                std::fs::read_to_string(&script.path).unwrap(),
                script.content
            );
        }
        assert!(activation
            .warnings
            .iter()
            .any(|w| w.contains("ghost") && w.contains("not in the catalogue")));
        assert_eq!(
            activation.warnings.len(),
            1,
            "unexpected warnings: {:?}",
            activation.warnings
        );
    }

    #[test]
    fn activation_uses_active_installation_directory_and_variables() {
        let (dir, service) = setup();
        let root = project_dir(&dir, "tools");
        let project = service
            .create_project("Active", &project_dir(&dir, "active"))
            .unwrap();
        service
            .pin_version(&project.id, "ripgrep", "16.0.0")
            .unwrap();
        let custom = project_dir(&dir, "custom-rg");
        let now = Utc::now();
        service
            .db
            .record_installation(&Installation {
                id: "inst-1".into(),
                package_id: PackageId::new("ripgrep").unwrap(),
                version: "16.0.0".into(),
                method: "archive".into(),
                source: "catalogue".into(),
                install_dir: Some(custom.to_string_lossy().to_string()),
                detected_version: Some("16.0.0".into()),
                available_version: None,
                verification_status: "verified".into(),
                env_status: "applied".into(),
                is_active: true,
                installed_at: now,
                updated_at: now,
            })
            .unwrap();

        let activation = service.preview_activation(&project.id, &root).unwrap();
        assert!(activation.warnings.is_empty(), "{:?}", activation.warnings);
        let ps = &activation.scripts[0];
        assert!(ps.content.contains(&custom.to_string_lossy().to_string()));

        // Whitespace in project names and pinned variable values are rendered safely.
        let data = ScriptData {
            ps_entries: vec!["C:\\O'Brien\\tools".into()],
            bash_entries: vec!["/home/o'brien/tools".into()],
            variables: vec![("TOOL_HOME".into(), "C:\\O'Brien\\tools".into())],
            warnings: Vec::new(),
        };
        let mut custom_project = project.clone();
        custom_project.name = "O'Brien's Project\nline".into();
        let now = Utc::now();
        let ps = powershell_script(&custom_project, &data, now);
        assert!(ps.contains("'C:\\O''Brien\\tools'"));
        assert!(ps.contains("$env:TOOL_HOME = 'C:\\O''Brien\\tools'"));
        assert!(ps.contains("# Project: O'Brien's Project line"));
        assert!(
            !ps.contains("\nline"),
            "control chars are stripped from comments"
        );
        let bash = bash_script(&custom_project, &data, now);
        assert!(bash.contains("'/home/o'\\''brien/tools'"));
        assert!(bash.contains("export TOOL_HOME='C:\\O'\\''Brien\\tools'"));
        assert!(bash.contains("# Project: O'Brien's Project line"));

        // Empty data produces valid comment-only scripts.
        let empty = ScriptData::default();
        let ps = powershell_script(&project, &empty, now);
        assert!(ps.contains("# No PATH entries are pinned."));
        assert!(ps.contains("# No environment variables are pinned."));
        let bash = bash_script(&project, &empty, now);
        assert!(bash.contains("# No PATH entries are pinned."));
        assert!(!bash.contains("_devforge_entries"));
    }

    #[test]
    fn non_archive_pins_without_matching_installation_are_skipped_with_warning() {
        let (dir, service) = setup();
        let root = dir.path().join("tools");
        let project = service
            .create_project("WinGet", &project_dir(&dir, "winget"))
            .unwrap();
        service
            .pin_version(&project.id, "python", "3.14.11")
            .unwrap();
        service
            .pin_version(&project.id, "ripgrep", "16.0.0")
            .unwrap();
        let activation = service.preview_activation(&project.id, &root).unwrap();
        assert!(activation
            .warnings
            .iter()
            .any(|w| w.contains("python") && w.contains("WinGet")));
        assert!(activation
            .warnings
            .iter()
            .any(|w| w.contains("ripgrep") && w.contains("not installed yet")));
        assert!(activation.scripts[0].content.contains("ripgrep"));
        assert!(!activation.scripts[0].content.contains("python"));
    }

    #[test]
    fn scan_detects_toolchain_files_and_resolves_versions() {
        let (dir, service) = setup();
        let path = project_dir(&dir, "scan-me");
        std::fs::write(path.join(".nvmrc"), "v26\n").unwrap();
        std::fs::write(path.join("go.mod"), "module example.com/x\n\ngo 1.27\n").unwrap();
        std::fs::write(path.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(
            path.join("pyproject.toml"),
            "[project]\nrequires-python = \">=3.14\"\n",
        )
        .unwrap();
        std::fs::write(path.join("Dockerfile"), "FROM scratch\n").unwrap();
        std::fs::write(path.join(".tool-versions"), "deno 2.9.10\n").unwrap();

        let result = service.scan(&path).unwrap();
        assert_eq!(result.name, "scan-me");
        assert_eq!(
            result.path,
            strip_verbatim(std::fs::canonicalize(&path).unwrap())
        );
        for expected in [
            ".nvmrc",
            "go.mod",
            "Cargo.toml",
            "pyproject.toml",
            "Dockerfile",
            ".tool-versions",
        ] {
            assert!(
                result.detected_files.iter().any(|f| f == expected),
                "missing detected file {expected}: {:?}",
                result.detected_files
            );
        }
        let by_pkg = |id: &str| {
            result
                .suggestions
                .iter()
                .find(|s| s.package_id == id)
                .unwrap_or_else(|| panic!("missing suggestion {id}: {:?}", result.suggestions))
        };
        let node = by_pkg("nodejs");
        assert_eq!(node.requested_version, "26");
        assert_eq!(node.resolved_version.as_deref(), Some("26.15.1"));
        assert_eq!(node.source, ".nvmrc");
        let go = by_pkg("go");
        assert_eq!(go.requested_version, "1.27");
        assert_eq!(go.resolved_version.as_deref(), Some("1.27.5"));
        let rust = by_pkg("rust");
        assert_eq!(rust.requested_version, "");
        assert_eq!(rust.resolved_version.as_deref(), Some("1.29.3"));
        assert_eq!(rust.latest_version.as_deref(), Some("1.29.3"));
        let python = by_pkg("python");
        assert_eq!(python.requested_version, "3.14");
        assert_eq!(python.resolved_version.as_deref(), Some("3.14.11"));
        let deno = by_pkg("deno");
        assert_eq!(deno.requested_version, "2.9.10");
        let docker = by_pkg("docker");
        assert_eq!(docker.resolved_version.as_deref(), Some("4.103.0"));
        // Presence-based nodejs hint from package.json is not present, and even if
        // it were, .nvmrc already claimed the package.
        assert!(result.notes.is_empty(), "{:?}", result.notes);
    }

    #[test]
    fn scan_reports_unmatched_versions_and_unknown_projects() {
        let (dir, service) = setup();
        let path = project_dir(&dir, "legacy");
        std::fs::write(path.join(".nvmrc"), "18.20.0\n").unwrap();
        std::fs::write(path.join("package.json"), "{}\n").unwrap();
        std::fs::write(path.join("rust-toolchain.toml"), "channel = \"1.75.0\"\n").unwrap();
        let result = service.scan(&path).unwrap();
        let node = result
            .suggestions
            .iter()
            .find(|s| s.package_id == "nodejs")
            .unwrap();
        assert_eq!(node.requested_version, "18.20.0");
        assert_eq!(node.resolved_version, None);
        assert_eq!(node.latest_version.as_deref(), Some("26.15.1"));
        assert!(result
            .notes
            .iter()
            .any(|n| n.contains("nodejs 18.20.0") && n.contains("latest: v26.15.1")));
        let rust = result
            .suggestions
            .iter()
            .find(|s| s.package_id == "rust")
            .unwrap();
        assert_eq!(rust.requested_version, "1.75.0");
        assert_eq!(rust.resolved_version, None);
        assert_eq!(rust.source, "rust-toolchain.toml");

        // Empty project directory produces a helpful note.
        let empty = service.scan(&project_dir(&dir, "empty")).unwrap();
        assert!(empty.suggestions.is_empty());
        assert!(empty.notes.iter().any(|n| n.contains("No known toolchain")));

        // Invalid paths error.
        assert!(service.scan(&dir.path().join("missing")).is_err());
        assert!(matches!(
            service.scan(&dir.path().join("scan-me")),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn scanner_helpers_handle_release_formats() {
        assert_eq!(normalize_requested_version("v22.1.0\r"), "22.1.0");
        assert_eq!(normalize_requested_version("lts/*"), "");
        assert_eq!(normalize_requested_version("system"), "");
        assert_eq!(
            extract_numeric_version(">=3.12,<4").as_deref(),
            Some("3.12")
        );
        assert_eq!(
            extract_numeric_version("~=3.11.2").as_deref(),
            Some("3.11.2")
        );
        assert_eq!(extract_numeric_version("any"), None);
        assert!(is_valid_env_name("GOPATH"));
        assert!(!is_valid_env_name("1BAD"));
        assert!(!is_valid_env_name("BAD-NAME"));

        let pkg = PackageDefinition {
            id: PackageId::new("nodejs").unwrap(),
            name: "Node.js".into(),
            description: String::new(),
            category: PackageCategory::Runtime,
            icon: None,
            homepage: None,
            license: None,
            versions: vec![
                RegistryVersion {
                    version: "20.1.0".into(),
                    is_default: false,
                    release_date: None,
                    download_url: None,
                    checksum: None,
                    size_bytes: None,
                    assets: Vec::new(),
                },
                RegistryVersion {
                    version: "20.11.1".into(),
                    is_default: false,
                    release_date: None,
                    download_url: None,
                    checksum: None,
                    size_bytes: None,
                    assets: Vec::new(),
                },
                RegistryVersion {
                    version: "22.0.0".into(),
                    is_default: true,
                    release_date: None,
                    download_url: None,
                    checksum: None,
                    size_bytes: None,
                    assets: Vec::new(),
                },
            ],
            dependencies: Vec::new(),
            detection: Default::default(),
            environment: None,
            verification: Default::default(),
            installation_method: InstallationMethod::Archive,
            tags: Vec::new(),
            platforms: vec![OsFamily::Windows],
            architectures: vec![crate::types::Architecture::X64],
            requires_admin: false,
            requires_restart: false,
            winget_id: None,
            installer_args: Vec::new(),
            aliases: Vec::new(),
            bundled: false,
        };
        assert_eq!(
            resolve_catalogue_version(&pkg, "20").as_deref(),
            Some("20.11.1")
        );
        assert_eq!(
            resolve_catalogue_version(&pkg, "20.1.0").as_deref(),
            Some("20.1.0")
        );
        assert_eq!(
            resolve_catalogue_version(&pkg, "").as_deref(),
            Some("22.0.0")
        );
        assert_eq!(resolve_catalogue_version(&pkg, "18"), None);
    }
}
