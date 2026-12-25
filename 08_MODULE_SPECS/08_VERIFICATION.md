# Module Spec: Verification

## Overview

The Verification module runs multiple checks to confirm installations are working correctly.

## Requirements

- Run command execution checks
- Run file presence checks
- Run registry entry checks
- Run Windows service checks
- Run WinGet listing checks
- Parallel execution where possible
- Detailed result reporting

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationRun {
    pub id: String,
    pub package_id: String,
    pub run_at: chrono::DateTime<chrono::Utc>,
    pub outcome: VerificationOutcome,
    pub checks: Vec<VerificationCheck>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationOutcome {
    Verified,
    Partial,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationCheck {
    pub check_type: CheckType,
    pub name: String,
    pub passed: bool,
    pub evidence: Option<String>,
    pub error: Option<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckType {
    Command,
    File,
    Registry,
    Service,
    WinGet,
}
```

### Service

```rust
pub struct VerificationService {
    ctx: Arc<AppContext>,
}

impl VerificationService {
    pub async fn verify(&self, package_id: &str) -> Result<VerificationRun>;
    pub async fn verify_package(&self, pkg: &PackageDefinition) -> Result<VerificationRun>;
    pub async fn run_check(&self, check: &VerificationCheckSpec) -> Result<VerificationCheck>;
}
```

### Check Execution

```rust
pub async fn verify_package(&self, pkg: &PackageDefinition) -> Result<VerificationRun> {
    let spec = &pkg.verification;
    let mut checks = Vec::new();
    
    // Run all checks in parallel
    let (cmd_results, file_results, reg_results, svc_results) = tokio::join!(
        self.run_command_checks(&spec.commands),
        self.run_file_checks(&spec.files),
        self.run_registry_checks(&spec.registry_keys),
        self.run_service_checks(&spec.services),
    );
    
    checks.extend(cmd_results);
    checks.extend(file_results);
    checks.extend(reg_results);
    checks.extend(svc_results);
    
    // Determine outcome
    let passed = checks.iter().filter(|c| c.passed).count();
    let total = checks.len();
    
    let outcome = if total == 0 {
        VerificationOutcome::Unknown
    } else if passed == total {
        VerificationOutcome::Verified
    } else if passed > 0 {
        VerificationOutcome::Partial
    } else {
        VerificationOutcome::Failed
    };
    
    Ok(VerificationRun {
        id: uuid::Uuid::new_v4().to_string(),
        package_id: pkg.id.clone(),
        run_at: chrono::Utc::now(),
        outcome,
        checks,
    })
}
```

### Command Check

```rust
async fn run_command_check(&self, cmd: &VerificationCommand) -> VerificationCheck {
    let start = Instant::now();
    
    let result = tokio::process::Command::new(&cmd.command)
        .args(&cmd.args)
        .output()
        .await;
    
    let duration_ms = start.elapsed().as_millis() as u64;
    
    match result {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let passed = if let Some(expected) = &cmd.expected_output {
                stdout.contains(expected)
            } else {
                output.status.success()
            };
            
            VerificationCheck {
                check_type: CheckType::Command,
                name: format!("{} {}", cmd.command, cmd.args.join(" ")),
                passed,
                evidence: Some(stdout.to_string()),
                error: None,
                duration_ms,
            }
        }
        Err(e) => VerificationCheck {
            check_type: CheckType::Command,
            name: format!("{} {}", cmd.command, cmd.args.join(" ")),
            passed: false,
            evidence: None,
            error: Some(e.to_string()),
            duration_ms,
        },
    }
}
```

## Implementation Notes

### Original Reference
- `../electron/main/services/detection/SoftwareDetector.ts` - Verification logic

### Key Improvements
1. Parallel check execution (tokio::join!)
2. Type-safe check types (enum, not string)
3. Better error handling (Result, not exceptions)
4. Duration tracking for each check

### Cross-Platform Considerations
- Command execution: Use `which` crate to find commands
- File checks: Standard fs operations
- Registry checks: Windows-only
- Service checks: Platform-specific

## Status

- [x] Types defined
- [x] Command checks
- [x] File checks
- [x] Registry checks
- [x] Service checks
- [x] WinGet checks
- [x] Parallel execution
- [x] Tauri commands
- [x] Frontend integration
- [x] Tests written

### Implementation Notes (2026-12-25)
- Phase 6: `install_verify` and `verification_history` commands; the Installed page exposes per-package Verify, a verification-history dialog with per-check evidence/errors, and toast results after runs.
- Implemented in `src-tauri/src/services/verification.rs`. Check categories run concurrently via scoped threads; command output is combined stdout+stderr (so `java -version` on stderr works). Each run is persisted in `verification_runs` and updates the active installation's `verification_status`. The `winget list` check is opt-out via `with_winget_checks(false)` for tests.