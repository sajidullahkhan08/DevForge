//! Installation planner: dependency resolution, cycle detection, topological
//! ordering, platform compatibility checks and disk-space estimates.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::error::{AppError, Result};
use crate::services::registry::RegistryService;
use crate::types::{
    Architecture, DependencyKind, InstallRequest, InstallationMethod, InstallationPlan, OsFamily,
    PackageDefinition, PlanAction, PlanStep,
};
use crate::utils::path::expand_template;
use crate::utils::version::{compare_versions, versions_equal};

/// Builds `InstallationPlan`s from registry data and (optionally) detection
/// results.
pub struct Planner {
    registry: Arc<RegistryService>,
    os: OsFamily,
    arch: Architecture,
    install_root: std::path::PathBuf,
}

impl Planner {
    pub fn new(registry: Arc<RegistryService>, install_root: std::path::PathBuf) -> Self {
        Self {
            registry,
            os: OsFamily::current(),
            arch: Architecture::current(),
            install_root,
        }
    }

    pub fn with_platform(mut self, os: OsFamily, arch: Architecture) -> Self {
        self.os = os;
        self.arch = arch;
        self
    }

    /// Plan with no prior installed versions (everything is a fresh install).
    pub fn plan(&self, requests: Vec<InstallRequest>) -> Result<InstallationPlan> {
        self.plan_with_installed(requests, |_| None)
    }

    /// Build a plan, using `installed` to look up the currently installed
    /// version for a package id (e.g. from the database/detection cache).
    pub fn plan_with_installed<F>(
        &self,
        requests: Vec<InstallRequest>,
        installed: F,
    ) -> Result<InstallationPlan>
    where
        F: Fn(&str) -> Option<String>,
    {
        if requests.is_empty() {
            return Err(AppError::Validation(
                "at least one package is required to build a plan".into(),
            ));
        }

        let mut errors: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();

        // 1. Validate requested packages and versions.
        let mut requested: Vec<(PackageDefinition, Option<String>)> = Vec::new();
        let mut seen_requests: HashSet<String> = HashSet::new();
        for req in &requests {
            if !seen_requests.insert(req.package_id.to_string()) {
                warnings.push(format!(
                    "duplicate request for '{}' ignored",
                    req.package_id
                ));
                continue;
            }
            let Some(pkg) = self.registry.get(req.package_id.as_str()) else {
                errors.push(format!(
                    "package '{}' was not found in the catalogue",
                    req.package_id
                ));
                continue;
            };
            if let Some(version) = &req.version {
                if pkg.version(version).is_none() {
                    return Err(AppError::NotFound(format!(
                        "version '{}' of '{}' is not available",
                        version, req.package_id
                    )));
                }
            }
            requested.push((pkg, req.version.clone()));
        }
        if requested.is_empty() {
            return Err(AppError::Validation(errors.join("; ")));
        }

        // 2. Resolve required dependencies (transitive DFS post-order) while
        //    detecting cycles. Optional dependencies are skipped.
        let mut ordered: Vec<(
            PackageDefinition,
            bool,
            Option<DependencyKind>,
            Option<String>,
        )> = Vec::new();
        let mut visited: HashSet<String> = HashSet::new();
        let mut visiting: Vec<String> = Vec::new();
        for (pkg, _) in &requested {
            self.visit(
                pkg,
                false,
                None,
                None,
                &mut ordered,
                &mut visited,
                &mut visiting,
            )?;
        }

        // 3. Build steps in dependency order.
        let mut steps: Vec<PlanStep> = Vec::new();
        let mut total_size: u64 = 0;
        for (order, (pkg, is_dependency, dep_kind, dep_reason)) in ordered.into_iter().enumerate() {
            let requested_version = requested
                .iter()
                .find(|(p, _)| p.id == pkg.id)
                .and_then(|(_, v)| v.clone());
            let target_version = requested_version
                .clone()
                .or_else(|| pkg.default_version().map(|v| v.version.clone()))
                .unwrap_or_default();

            let installed_version = installed(pkg.id.as_str());
            let action = decide_action(&target_version, installed_version.as_deref());

            let mut step_warnings: Vec<String> = Vec::new();
            let mut estimated_size: Option<u64> = None;
            if !pkg.has_installable_version(self.os, self.arch) {
                let msg = format!(
                    "'{}' is not available for {}/{}",
                    pkg.id,
                    self.os.label(),
                    arch_label(self.arch)
                );
                errors.push(msg.clone());
                step_warnings.push(msg);
            } else if let Some(v) = pkg
                .version(&target_version)
                .or_else(|| pkg.default_version())
            {
                if pkg.installation_method == InstallationMethod::Archive {
                    if let Some((_, _, size)) = v.resolve_download(self.os, self.arch) {
                        estimated_size = size.or(v.size_bytes);
                    }
                    if estimated_size.is_none() {
                        step_warnings.push("download size is not published by upstream".into());
                    }
                }
                if step_warnings.is_empty()
                    && !versions_equal(&v.version, &target_version)
                    && !target_version.is_empty()
                {
                    step_warnings.push(format!(
                        "pinned version '{}' not found; using '{}'",
                        target_version, v.version
                    ));
                }
            }
            if action == PlanAction::Skip {
                step_warnings.clear();
            }
            if pkg.requires_admin && action != PlanAction::Skip {
                step_warnings.push("requires administrator privileges".into());
            }
            if pkg.requires_restart && action != PlanAction::Skip {
                step_warnings.push("a restart is required after installation".into());
            }
            if is_dependency && installed_version.is_none() && dep_reason.is_none() {
                step_warnings.push("dependency: required by a requested package".into());
            }

            let install_dir = self.versioned_install_dir(&pkg, &target_version);
            let environment_changes = pkg
                .environment
                .as_ref()
                .map(|env| {
                    env.path_entries_for(self.os)
                        .iter()
                        .filter_map(|template| {
                            let expanded = expand_template(template, &install_dir);
                            if expanded.trim().is_empty() {
                                None
                            } else {
                                Some(format!("PATH += {expanded}"))
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let verification_checks = pkg
                .verification
                .commands
                .iter()
                .map(|c| {
                    if c.args.is_empty() {
                        c.command.clone()
                    } else {
                        format!("{} {}", c.command, c.args.join(" "))
                    }
                })
                .chain(pkg.verification.files.iter().map(|f| format!("file: {f}")))
                .chain(
                    pkg.verification
                        .registry_keys
                        .iter()
                        .map(|k| format!("registry: {k}")),
                )
                .chain(
                    pkg.verification
                        .services
                        .iter()
                        .map(|s| format!("service: {s}")),
                )
                .collect::<Vec<_>>();

            if action != PlanAction::Skip {
                total_size += estimated_size.unwrap_or(0);
                if estimated_size.is_none()
                    && pkg.installation_method == InstallationMethod::Archive
                {
                    warnings.push(format!(
                        "size of '{}' is unknown; disk estimate may be low",
                        pkg.id
                    ));
                }
                warnings.extend(
                    step_warnings
                        .iter()
                        .filter(|w| w.starts_with("dependency:") || w.starts_with("requires admin"))
                        .map(|w| format!("{}: {}", pkg.name, w)),
                );
            }

            let method = pkg.installation_method;
            steps.push(PlanStep {
                order: order + 1,
                package_id: pkg.id.clone(),
                name: pkg.name.clone(),
                version: Some(target_version).filter(|v| !v.is_empty()),
                action,
                method,
                is_dependency,
                dependency_kind: dep_kind,
                reason: dep_reason,
                requires_admin: pkg.requires_admin,
                requires_restart: pkg.requires_restart,
                estimated_size_bytes: estimated_size,
                environment_changes,
                verification_checks,
                warnings: step_warnings,
                already_installed_version: installed_version,
            });
        }

        // 4. Disk space check.
        let disk_free = disk_free_bytes(&self.install_root);
        if let Some(free) = disk_free {
            if total_size > 0 && free < total_size {
                warnings.push(format!(
                    "insufficient disk space: need {} MB, only {} MB free",
                    total_size / (1024 * 1024),
                    free / (1024 * 1024)
                ));
            }
        }

        let requires_admin = steps
            .iter()
            .any(|s| s.requires_admin && s.action != PlanAction::Skip);
        let requires_restart = steps
            .iter()
            .any(|s| s.requires_restart && s.action != PlanAction::Skip);
        Ok(InstallationPlan {
            id: uuid::Uuid::new_v4().to_string(),
            created_at: chrono::Utc::now(),
            requests,
            steps,
            warnings,
            errors,
            disk_free_bytes: disk_free,
            total_estimated_size_bytes: total_size,
            requires_admin,
            requires_restart,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn visit(
        &self,
        pkg: &PackageDefinition,
        is_dependency: bool,
        dep_kind: Option<DependencyKind>,
        reason: Option<String>,
        ordered: &mut Vec<(
            PackageDefinition,
            bool,
            Option<DependencyKind>,
            Option<String>,
        )>,
        visited: &mut HashSet<String>,
        visiting: &mut Vec<String>,
    ) -> Result<()> {
        let id = pkg.id.to_string();
        if visited.contains(&id) {
            return Ok(());
        }
        if let Some(pos) = visiting.iter().position(|v| v == &id) {
            let mut cycle = visiting[pos..].to_vec();
            cycle.push(id);
            return Err(AppError::Validation(format!(
                "circular dependency detected: {}",
                cycle.join(" -> ")
            )));
        }
        visiting.push(id.clone());
        for dep in &pkg.dependencies {
            if dep.kind == DependencyKind::Optional {
                continue;
            }
            let Some(dep_pkg) = self.registry.get(dep.package_id.as_str()) else {
                return Err(AppError::Validation(format!(
                    "package '{}' depends on unknown package '{}'",
                    pkg.id, dep.package_id
                )));
            };
            let dep_reason = dep
                .reason
                .clone()
                .or_else(|| Some(format!("required by {}", pkg.name)));
            self.visit(
                &dep_pkg,
                true,
                Some(dep.kind),
                dep_reason,
                ordered,
                visited,
                visiting,
            )?;
        }
        visiting.pop();
        visited.insert(id);
        ordered.push((pkg.clone(), is_dependency, dep_kind, reason));
        Ok(())
    }

    fn versioned_install_dir(&self, pkg: &PackageDefinition, version: &str) -> std::path::PathBuf {
        let safe_version = version.replace(['/', '\\', ':'], "_");
        self.install_root.join(pkg.id.as_str()).join(safe_version)
    }
}

fn decide_action(target_version: &str, installed_version: Option<&str>) -> PlanAction {
    match installed_version {
        None => PlanAction::Install,
        Some(current) if target_version.is_empty() || versions_equal(current, target_version) => {
            PlanAction::Skip
        }
        Some(current) => match compare_versions(target_version, current) {
            std::cmp::Ordering::Greater => PlanAction::Update,
            _ => PlanAction::Reinstall,
        },
    }
}

fn arch_label(arch: Architecture) -> &'static str {
    match arch {
        Architecture::X64 => "x64",
        Architecture::X86 => "x86",
        Architecture::Arm64 => "arm64",
    }
}

/// Free bytes on the volume containing `path` (walks up to the nearest
/// existing ancestor). Returns `None` when it cannot be determined.
pub fn disk_free_bytes(path: &std::path::Path) -> Option<u64> {
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        if !probe.pop() {
            return None;
        }
    }
    disk_free_for_existing(&probe)
}

#[cfg(windows)]
fn disk_free_for_existing(path: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_to_caller: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free_to_caller), None, None)
    };
    ok.ok().map(|_| free_to_caller)
}

#[cfg(not(windows))]
fn disk_free_for_existing(path: &std::path::Path) -> Option<u64> {
    // Portable best-effort: `df -Pk` is available on macOS and Linux.
    let output = std::process::Command::new("df")
        .arg("-Pk")
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().nth(1)?;
    let blocks_kb: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    Some(blocks_kb * 1024)
}

/// Check a dependency graph for cycles without building a full plan.
pub fn find_cycle(registry: &RegistryService, start: &str) -> Option<Vec<String>> {
    let mut visiting: Vec<String> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();
    fn walk(
        registry: &RegistryService,
        id: &str,
        visiting: &mut Vec<String>,
        visited: &mut HashSet<String>,
    ) -> Option<Vec<String>> {
        if let Some(pos) = visiting.iter().position(|v| v == id) {
            let mut cycle = visiting[pos..].to_vec();
            cycle.push(id.to_string());
            return Some(cycle);
        }
        if !visited.insert(id.to_string()) {
            return None;
        }
        visiting.push(id.to_string());
        if let Some(pkg) = registry.get(id) {
            for dep in &pkg.dependencies {
                if let Some(cycle) = walk(registry, dep.package_id.as_str(), visiting, visited) {
                    return Some(cycle);
                }
            }
        }
        visiting.pop();
        None
    }
    walk(registry, start, &mut visiting, &mut visited)
}

/// Returns map of package id -> package name for plan formatting.
pub fn package_names(registry: &RegistryService) -> HashMap<String, String> {
    registry
        .packages()
        .into_iter()
        .map(|p| (p.id.to_string(), p.name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::PackageId;

    fn planner() -> Planner {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let root = std::env::temp_dir().join("devforge-planner-tests");
        Planner::new(registry, root).with_platform(OsFamily::Windows, Architecture::X64)
    }

    fn req(id: &str) -> InstallRequest {
        InstallRequest {
            package_id: PackageId::new(id).unwrap(),
            version: None,
        }
    }

    #[test]
    fn plan_orders_dependencies_first() {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        // Inject a custom package set into a fresh registry via file-less helper:
        // use the embedded "systems" style scenario by planning ripgrep (no deps)
        // and a synthetic package with a dependency using a temporary catalogue file.
        let dir = tempfile::tempdir().unwrap();
        let extra = dir.path().join("extra.json");
        std::fs::write(
            &extra,
            serde_json::json!({
                "packages": [
                    {
                        "id": "app",
                        "name": "App",
                        "category": "developerTool",
                        "installationMethod": "winget",
                        "wingetId": "Example.App",
                        "platforms": ["windows"],
                        "architectures": ["x64"],
                        "versions": [{"version": "1.0.0", "isDefault": true}],
                        "dependencies": [
                            {"packageId": "lib", "kind": "required", "reason": "runtime library"},
                            {"packageId": "ripgrep", "kind": "optional"}
                        ]
                    },
                    {
                        "id": "lib",
                        "name": "Lib",
                        "category": "developerTool",
                        "installationMethod": "winget",
                        "wingetId": "Example.Lib",
                        "platforms": ["windows"],
                        "architectures": ["x64"],
                        "versions": [{"version": "2.0.0", "isDefault": true}]
                    }
                ]
            })
            .to_string(),
        )
        .unwrap();
        registry.load_package_file(&extra).unwrap();
        let planner = Planner::new(
            registry,
            std::env::temp_dir().join("devforge-planner-tests"),
        )
        .with_platform(OsFamily::Windows, Architecture::X64);

        let plan = planner.plan(vec![req("app")]).unwrap();
        let ids: Vec<_> = plan
            .steps
            .iter()
            .map(|s| s.package_id.to_string())
            .collect();
        assert_eq!(ids, vec!["lib", "app"]);
        assert!(plan.steps[0].is_dependency);
        assert!(!plan.steps[1].is_dependency);
        assert_eq!(
            plan.steps[0].dependency_kind,
            Some(DependencyKind::Required)
        );
        assert_eq!(plan.steps[0].action, PlanAction::Install);
        assert_eq!(plan.steps[0].reason.as_deref(), Some("runtime library"));
        assert!(plan.errors.is_empty(), "errors: {:?}", plan.errors);
    }

    #[test]
    fn detects_cycles() {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let dir = tempfile::tempdir().unwrap();
        let extra = dir.path().join("cycle.json");
        std::fs::write(
            &extra,
            serde_json::json!({
                "packages": [
                    {
                        "id": "a", "name": "A", "category": "utility",
                        "installationMethod": "winget", "wingetId": "X.A",
                        "versions": [{"version": "1.0.0"}],
                        "dependencies": [{"packageId": "b"}]
                    },
                    {
                        "id": "b", "name": "B", "category": "utility",
                        "installationMethod": "winget", "wingetId": "X.B",
                        "versions": [{"version": "1.0.0"}],
                        "dependencies": [{"packageId": "a"}]
                    }
                ]
            })
            .to_string(),
        )
        .unwrap();
        registry.load_package_file(&extra).unwrap();
        let planner = Planner::new(registry.clone(), std::env::temp_dir())
            .with_platform(OsFamily::Windows, Architecture::X64);
        let err = planner.plan(vec![req("a")]).unwrap_err();
        assert!(err.to_string().contains("circular dependency"));
        assert!(find_cycle(&registry, "a").is_some());
        assert!(find_cycle(&registry, "ripgrep").is_none());
    }

    #[test]
    fn skip_update_reinstall_actions() {
        let p = planner();
        let plan = p
            .plan_with_installed(vec![req("nodejs"), req("python")], |id| match id {
                "nodejs" => Some("26.15.1".to_string()),
                "python" => Some("3.13.0".to_string()),
                _ => None,
            })
            .unwrap();
        let node = plan
            .steps
            .iter()
            .find(|s| s.package_id.as_str() == "nodejs")
            .unwrap();
        assert_eq!(node.action, PlanAction::Skip);
        let python = plan
            .steps
            .iter()
            .find(|s| s.package_id.as_str() == "python")
            .unwrap();
        assert_eq!(python.action, PlanAction::Update);
        assert_eq!(python.already_installed_version.as_deref(), Some("3.13.0"));

        // Pinning a version absent from upstream is rejected.
        let bad = InstallRequest {
            package_id: PackageId::new("nodejs").unwrap(),
            version: Some("0.0.1".into()),
        };
        assert!(matches!(
            p.plan(vec![bad]).unwrap_err(),
            AppError::NotFound(_)
        ));

        // Pinning an older version results in a Reinstall/switch action.
        let older = InstallRequest {
            package_id: PackageId::new("nodejs").unwrap(),
            version: Some("26.15.1".into()),
        };
        let plan = p
            .plan_with_installed(vec![older], |_| Some("27.0.0".into()))
            .unwrap();
        assert_eq!(plan.steps[0].action, PlanAction::Reinstall);
    }

    #[test]
    fn incompatible_platform_produces_plan_error() {
        let registry = Arc::new(RegistryService::load_embedded().unwrap());
        let p = Planner::new(registry, std::env::temp_dir())
            .with_platform(OsFamily::Linux, Architecture::X64);
        let plan = p.plan(vec![req("python")]).unwrap();
        assert!(plan.errors.iter().any(|e| e.contains("not available")));
        assert_eq!(plan.steps[0].action, PlanAction::Install);
    }

    #[test]
    fn estimates_size_and_env_changes() {
        let p = planner();
        // `go` publishes an archive size and a `bin` PATH entry.
        let plan = p.plan(vec![req("go")]).unwrap();
        let step = &plan.steps[0];
        assert_eq!(step.package_id.as_str(), "go");
        assert!(step.version.is_some());
        assert!(
            step.estimated_size_bytes.is_some(),
            "go should have a published download size"
        );
        assert_eq!(
            plan.total_estimated_size_bytes,
            step.estimated_size_bytes.unwrap()
        );
        assert!(step.environment_changes[0].starts_with("PATH += "));
        assert!(
            step.environment_changes[0].ends_with("bin"),
            "go PATH entry should point at the bin directory: {:?}",
            step.environment_changes
        );
        assert!(step
            .verification_checks
            .iter()
            .any(|c| c.contains("go version")));
        assert!(plan.errors.is_empty(), "errors: {:?}", plan.errors);

        // GitHub-hosted archives no longer publish a size; the planner warns
        // instead of failing.
        let plan = p.plan(vec![req("ripgrep")]).unwrap();
        let step = &plan.steps[0];
        assert_eq!(step.package_id.as_str(), "ripgrep");
        assert!(step.estimated_size_bytes.is_none());
        assert!(plan
            .warnings
            .iter()
            .any(|w| w.contains("size of 'ripgrep' is unknown")));
        assert!(plan.errors.is_empty(), "errors: {:?}", plan.errors);
    }

    #[test]
    fn admin_and_restart_flags_propagate() {
        let p = planner();
        let plan = p.plan(vec![req("docker")]).unwrap();
        assert!(plan.requires_admin);
        assert!(plan.requires_restart);
        assert!(plan.steps[0].warnings.iter().any(|w| w.contains("restart")));
    }

    #[test]
    fn empty_requests_are_rejected() {
        let p = planner();
        assert!(p.plan(vec![]).is_err());
        let missing = InstallRequest {
            package_id: PackageId::new("does-not-exist").unwrap(),
            version: None,
        };
        assert!(p.plan(vec![missing]).is_err());
    }

    #[test]
    fn disk_free_is_reported_for_existing_dir() {
        let p = planner();
        let plan = p.plan(vec![req("fd")]).unwrap();
        if cfg!(windows) {
            assert!(plan.disk_free_bytes.unwrap() > 0);
        }
    }

    #[test]
    fn nodejs_plan_resolves_download_size() {
        let p = planner();
        let plan = p.plan(vec![req("nodejs")]).unwrap();
        let node = &plan.steps[0];
        // Node.js upstream doesn't publish sizes; warnings/disk estimate handled.
        assert_eq!(node.method, InstallationMethod::Archive);
        assert!(node.estimated_size_bytes.is_none());
        assert!(plan
            .warnings
            .iter()
            .any(|w| w.contains("size of 'nodejs' is unknown")));
    }

    #[test]
    fn names_map_covers_catalogue() {
        let p = planner();
        let names = package_names(&p.registry);
        assert_eq!(names.get("ripgrep").map(String::as_str), Some("ripgrep"));
        assert!(names.len() >= 15);
    }
}
