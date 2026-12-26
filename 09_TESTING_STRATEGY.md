# 09. Testing Strategy

## 9.1 Overview

Comprehensive testing strategy for DevForge Rust Edition targeting > 80% code coverage.

## 9.2 Test Types

### 9.2.1 Unit Tests

**Scope**: Individual functions, methods, and small modules

**Tools**: `cargo test`, `mockall`

**Coverage Target**: > 90% for core logic

**Examples**:
- Version comparison
- Dependency resolution
- Cycle detection
- Topological sort
- Text matching/scoring
- Path manipulation
- Checksum verification

### 9.2.2 Integration Tests

**Scope**: Service interactions, database operations, file system

**Tools**: `cargo test`, `tempfile`, `mockall`

**Coverage Target**: > 70% for service layer

**Examples**:
- Discovery service with mock registry
- Installation flow with temp directories
- Database CRUD operations
- Environment variable management
- Download with mock HTTP server

### 9.2.3 E2E Tests

**Scope**: Full user flows through Tauri

**Tools**: Tauri testing framework, Playwright

**Coverage Target**: Critical paths only

**Examples**:
- Search and install package
- Verify installation
- Configure environment
- Create project and generate script

### 9.2.4 Property Tests

**Scope**: Invariants and edge cases

**Tools**: `proptest`

**Examples**:
- Version comparison is transitive
- Topological sort produces valid ordering
- PATH deduplication is idempotent
- Checksum verification is deterministic

## 9.3 Test Organization

```
tests/
├── unit/
│   ├── version_test.rs
│   ├── planning_test.rs
│   ├── discovery_test.rs
│   └── ...
├── integration/
│   ├── discovery_integration_test.rs
│   ├── install_integration_test.rs
│   ├── database_integration_test.rs
│   └── ...
├── e2e/
│   ├── search_install_test.rs
│   ├── environment_test.rs
│   └── ...
└── common/
    ├── mod.rs
    ├── fixtures.rs
    └── mocks.rs
```

## 9.4 Mocking Strategy

### Trait Mocking with mockall

```rust
#[cfg(test)]
use mockall::automock;

#[automock]
trait Platform {
    fn get_env_var(&self, name: &str, scope: EnvScope) -> Result<Option<String>>;
    fn set_env_var(&self, name: &str, value: &str, scope: EnvScope) -> Result<()>;
    // ...
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_env_service() {
        let mut mock_platform = MockPlatform::new();
        mock_platform
            .expect_get_env_var()
            .returning(|_, _| Ok(Some("value".to_string())));
        
        let service = EnvironmentService::new(mock_platform);
        // test...
    }
}
```

### Database Mocking

```rust
#[cfg(test)]
fn create_test_db() -> Database {
    let temp_dir = tempfile::tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    Database::new(&db_path).unwrap()
}
```

## 9.5 Test Coverage

### Tools
- `cargo-tarpaulin` for coverage
- `cargo-llvm-cov` for accurate coverage

### Targets

| Module | Target Coverage |
|---|---|
| Types | 100% |
| Version | 100% |
| Planning | > 90% |
| Discovery | > 85% |
| Detection | > 80% |
| Verification | > 85% |
| Environment | > 85% |
| Download | > 80% |
| Database | > 90% |
| Registry | > 90% |
| Services | > 80% |
| **Overall** | **> 80%** |

## 9.6 CI/CD Testing

### GitHub Actions

```yaml
name: CI

on: [push, pull_request]

jobs:
  test:
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [windows-latest, macos-latest, ubuntu-latest]
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: actions/setup-node@v4
        with:
          node-version: 20
      - run: cargo test
      - run: cargo clippy -- -D warnings
      - run: cargo fmt --check
      - run: npm test
```

## 9.7 Performance Testing

### Benchmarks

```rust
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn bench_version_compare(c: &mut Criterion) {
    c.bench_function("compare_versions", |b| {
        b.iter(|| compare_versions(black_box("1.2.3"), black_box("1.2.4")))
    });
}

criterion_group!(benches, bench_version_compare);
criterion_main!(benches);
```

### Performance Targets

| Operation | Target | Measurement |
|---|---|---|
| Search | < 500ms | Criterion |
| Plan generation | < 200ms | Criterion |
| Detection (single) | < 100ms | Criterion |
| Verification (single) | < 2s | Criterion |
| Download (1MB) | < 1s | Criterion |

## 9.8 Test Data

### Fixtures

- Sample package definitions (JSON)
- Sample registry entries
- Sample WinGet responses
- Sample download files (small ZIPs)
- Sample activation scripts

### Mock Servers

- Mock WinGet REST API
- Mock vendor feed endpoints
- Mock download servers

## 9.8.1 Actual Test Suites (as of v2.0.0, 2026-12-26)

The planned tooling above (criterion, proptest, Playwright/WebDriver) was intentionally not adopted;
the delivered project uses built-in Rust tests plus Vitest/Testing Library.

### Rust backend - `cargo test --manifest-path src-tauri/Cargo.toml` (146 tests on Windows, 136 on Linux)
- Inline `#[cfg(test)]` modules across types, version/text/path utilities, storage (SQLite in-memory + temp config files + legacy foreign-schema backup/recreate), registry + catalogue validation, discovery, planner, download (local mock HTTP server), archive extraction guards (zip/tar.gz), install engine + queue, platform/in-memory implementation, detection, verification, environment, projects and `AppContext` end-to-end workflows.
- Tests use `tempfile` and an in-memory platform implementation so they run without admin rights or network access.
- Cross-platform: test fixtures use host-neutral paths (POSIX-style entries joined with the platform separator via `utils::path::join_path_list`, or platform-appropriate commands) and Windows-only cases (registry/command/WinGet checks) are gated with `#[cfg(windows)]`, so the same suite runs on Windows and Linux CI with platform-specific tests excluded where appropriate. Verified on Windows (146 passed) and Ubuntu 24.04 WSL (136 passed).

### Frontend - `npm test` (Vitest + jsdom + Testing Library; 13 files, 49 tests)
- `src/test/helpers.tsx` mocks `invoke` with per-command handlers and records calls (`callsFor`); `src/test/fixtures.ts` provides typed fixtures for every mocked command.
- Page/component tests: Dashboard, Discover, Installed, Profiles, Projects, Queue, Environment, History, Settings, `PlanDialog`, `Sidebar`, `ErrorBoundary`.
- `npm run build` runs `tsc --noEmit` in strict mode (`noUnusedLocals`, `noUncheckedIndexedAccess`) before Vite bundling.

### Manual / smoke coverage
- Release binary startup smoke test (process stays alive, creates `config.json` + `devforge.db`) - see `10_BUILD_DEPLOY.md`.
- Legacy-data isolation smoke test: release binary started with `DEVFORGE_DATA_DIR` pointing at a temp copy of the Electron `devforge.db` (foreign schema, `user_version=1`); the DB is moved to `devforge.db.bak` and a fresh schema is created, so Dashboard/Installed load instead of failing with an INTEGER-to-String mapping error.
- CI: `.github/workflows/ci.yml` runs fmt, clippy, Rust tests (Windows + Ubuntu) and frontend build/tests; `.github/workflows/release.yml` runs both suites, builds the NSIS installer and publishes it to GitHub Releases on `v*` tags.
- Not automated: real WinGet/network installs, interactive WebView2 GUI clicks, NSIS installer execution, macOS/Linux runtime checks.

## 9.9 Testing Checklist

### Before Each PR
- [ ] All tests pass
- [ ] No clippy warnings
- [ ] Code formatted
- [ ] Coverage maintained
- [ ] No new warnings

### Before Release
- [ ] All tests pass on all platforms
- [ ] E2E tests pass
- [ ] Performance benchmarks pass
- [ ] Security audit clean
- [ ] Documentation updated