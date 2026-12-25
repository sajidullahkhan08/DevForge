# Module Spec: Planning

## Overview

The Planning module generates installation plans with dependency resolution, topological ordering, and cycle detection.

## Requirements

- Resolve dependencies (required/optional)
- Detect circular dependencies
- Topologically order steps
- Estimate disk space
- Detect already-installed packages
- Generate warnings and errors

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Planner {
    registry: Arc<RegistryService>,
    detection: Arc<DetectionService>,
}

impl Planner {
    pub async fn plan(&self, requests: Vec<InstallRequest>) -> Result<InstallationPlan>;
}
```

### Algorithm

```rust
pub async fn plan(&self, requests: Vec<InstallRequest>) -> Result<InstallationPlan> {
    // 1. Load package definitions
    let packages = self.load_packages(&requests).await?;
    
    // 2. Resolve dependencies (transitive closure)
    let all_packages = self.resolve_dependencies(&packages).await?;
    
    // 3. Detect cycles
    if let Some(cycle) = detect_cycles(&all_packages) {
        return Err(DevForgeError::Validation(
            format!("Circular dependency detected: {:?}", cycle)
        ));
    }
    
    // 4. Topological sort
    let ordered = topological_sort(&all_packages)?;
    
    // 5. Check already installed
    let steps = self.build_steps(&ordered).await?;
    
    // 6. Estimate disk space
    let total_size = steps.iter().map(|s| s.estimated_size_bytes.unwrap_or(0)).sum();
    
    // 7. Generate warnings/errors
    let (warnings, errors) = self.validate_plan(&steps);
    
    Ok(InstallationPlan {
        id: uuid::Uuid::new_v4().to_string(),
        created_at: chrono::Utc::now(),
        requests,
        steps,
        warnings,
        errors,
        disk_free_bytes: self.get_disk_free().await.ok(),
        total_estimated_size_bytes: total_size,
        requires_admin: steps.iter().any(|s| s.requires_admin),
        requires_restart: steps.iter().any(|s| s.requires_restart),
    })
}
```

### Dependency Resolution

```rust
fn resolve_dependencies(&self, packages: &[PackageDefinition]) -> Result<Vec<PackageDefinition>> {
    let mut resolved = Vec::new();
    let mut visited = HashSet::new();
    let mut visiting = HashSet::new();
    
    for pkg in packages {
        self.visit(pkg, &mut resolved, &mut visited, &mut visiting)?;
    }
    
    Ok(resolved)
}

fn visit(
    &self,
    pkg: &PackageDefinition,
    resolved: &mut Vec<PackageDefinition>,
    visited: &mut HashSet<String>,
    visiting: &mut HashSet<String>,
) -> Result<()> {
    if visited.contains(&pkg.id) {
        return Ok(());
    }
    
    if visiting.contains(&pkg.id) {
        return Err(DevForgeError::Validation("Cycle detected".to_string()));
    }
    
    visiting.insert(pkg.id.clone());
    
    // Resolve dependencies
    for dep in &pkg.dependencies {
        if let Some(dep_pkg) = self.registry.get(&dep.package_id) {
            self.visit(&dep_pkg, resolved, visited, visiting)?;
        }
    }
    
    visiting.remove(&pkg.id);
    visited.insert(pkg.id.clone());
    resolved.push(pkg.clone());
    
    Ok(())
}
```

### Topological Sort (Kahn's Algorithm)

```rust
fn topological_sort(packages: &[PackageDefinition]) -> Result<Vec<PackageDefinition>> {
    // Build adjacency list
    let mut in_degree: HashMap<String, usize> = HashMap::new();
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    
    for pkg in packages {
        in_degree.entry(pkg.id.clone()).or_insert(0);
        for dep in &pkg.dependencies {
            adj.entry(dep.package_id.clone())
                .or_default()
                .push(pkg.id.clone());
            *in_degree.entry(pkg.id.clone()).or_insert(0) += 1;
        }
    }
    
    // Kahn's algorithm
    let mut queue: VecDeque<String> = in_degree
        .iter()
        .filter(|&(_, &deg)| deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    
    let mut result = Vec::new();
    
    while let Some(id) = queue.pop_front() {
        if let Some(pkg) = packages.iter().find(|p| p.id == id) {
            result.push(pkg.clone());
        }
        
        if let Some(neighbors) = adj.get(&id) {
            for neighbor in neighbors {
                if let Some(deg) = in_degree.get_mut(neighbor) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(neighbor.clone());
                    }
                }
            }
        }
    }
    
    if result.len() != packages.len() {
        return Err(DevForgeError::Validation("Cycle detected".to_string()));
    }
    
    Ok(result)
}
```

## Implementation Notes

### Original Reference
- `../electron/main/services/install/InstallationEngine.ts` - Planning logic

### Key Improvements
1. Clear algorithm (Kahn's for topo sort, DFS for cycle detection)
2. Type-safe dependency kinds
3. Simpler validation
4. Better error messages

## Status

- [x] Types defined
- [x] Dependency resolution
- [x] Cycle detection
- [x] Topological sort
- [x] Step building
- [x] Disk space estimation
- [x] Validation
- [x] Tauri commands
- [x] Tests written

### Implementation Notes (2026-12-25)
- Phase 6: `install_plan` and `profile_plan` (via `AppContext`/`profiles`) return plans consumed by the shared `PlanDialog` (errors, warnings, admin/restart flags, environment changes, verification checks, disk free, installed version), used from Discover, Profiles, Installed, Dashboard and Profiles work flows.
- Implemented in `src-tauri/src/services/planner.rs`. Ordering uses deterministic DFS post-order (dependencies before dependents) rather than Kahn's algorithm; cycles are reported with the full path (`a -> b -> a`). Optional dependencies are not auto-installed. Disk free on Windows uses `GetDiskFreeSpaceExW`; on macOS/Linux `df -Pk`. Incompatible packages surface in `plan.errors` and as step warnings while the plan is still returned for display.