# 10. Build & Deployment

## 10.0 Actual Implementation (Phase 8, 2026-12-25/26)

The project uses the `@tauri-apps/cli` npm dev dependency (no global `cargo tauri` required):

```bash
npm install
npm run tauri dev     # development app (Vite + Tauri)
npm run tauri build   # production build + NSIS installer
```

- Build outputs (from `src-tauri/tauri.conf.json`): `src-tauri/target/release/devforge.exe` and the
  Windows NSIS installer in `src-tauri/target/release/bundle/nsis/`.
- Release profile (`src-tauri/Cargo.toml`): `opt-level = 3`, LTO, `codegen-units = 1`, `strip =
  true`, `panic = "abort"`.
- Bundle metadata: product name `DevForge`, identifier `com.devforge.desktop` (avoids the
  `.app` suffix that conflicts with macOS bundle extensions), version `2.0.0`,
  publisher/copyright/homepage, category `DeveloperTool`, current-user NSIS install mode.
- `beforeBuildCommand` runs `npm run build` (`tsc --noEmit && vite build`) and embeds `../dist`.
- CI and release automation are committed in `.github/workflows/` (updated 2026-12-26):
  `ci.yml` runs Rust (Windows + Ubuntu) and Frontend checks on every push/PR, and `release.yml`
  builds the Windows NSIS installer, runs both test suites, and publishes the installer to a
  GitHub Release when a `v*` tag is pushed (or uploads it as a workflow artifact on manual
  dispatch). See 10.2.
- Release process for `v2.0.0`: bump/verify version 2.0.0 in `package.json`,
  `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, merge green CI on `main`, then push tag
  `v2.0.0`. The `Release` workflow attaches `DevForge_2.0.0_x64-setup.exe` to the GitHub Release.
- Actual local outputs (2026-12-26): `devforge.exe` 11.05 MB; `DevForge_2.0.0_x64-setup.exe`
  3.98 MiB in `src-tauri/target/release/bundle/nsis/` (also uploaded by the release workflow).
- Smoke test (2026-12-26): the release exe was started with `DEVFORGE_DATA_DIR` pointing at an
  empty temp directory; it stayed alive for 8 seconds at ~23-31 MB working set across runs and created
  `config.json` plus `devforge.db` (SQLite, WAL). It was also launched against a copy of the legacy
  Electron `devforge.db` (foreign schema, `PRAGMA user_version=1`): the incompatible file was moved
  to `devforge.db.bak` and a fresh database was created, so Dashboard/Installed no longer fail with
  `Invalid column type Integer`. The NSIS installer was not executed automatically (it writes to the
  user profile); install it manually to verify shortcuts and uninstall. The installer is unsigned, so
  SmartScreen shows an unknown-publisher prompt.
- Module specs with remaining unchecked items: `08_MODULE_SPECS/05_DATABASE.md`
  "Backup/restore" (settings reset and per-change environment backups exist; a dedicated backup
  of the SQLite database file is not exposed in the UI).

## 10.1 Build Process

### Development Build

```bash
# Start dev server with HMR
cargo tauri dev
```

### Production Build

```bash
# Full production build
cargo tauri build
```

### Build Outputs

| Platform | Format | Location |
|---|---|---|
| Windows | NSIS installer | `target/release/bundle/nsis/` |
| Windows | MSI installer | `target/release/bundle/msi/` |
| macOS | DMG | `target/release/bundle/dmg/` |
| macOS | App bundle | `target/release/bundle/macos/` |
| Linux | AppImage | `target/release/bundle/appimage/` |
| Linux | DEB package | `target/release/bundle/deb/` |
| Linux | RPM package | `target/release/bundle/rpm/` |

## 10.2 CI/CD Pipeline

Two workflows live in `.github/workflows/` (these files are the source of truth):

| Workflow | Trigger | Jobs | Result |
|---|---|---|---|
| `ci.yml` | push to `main`, pull requests | `Rust (windows-latest)`, `Rust (ubuntu-latest)`, `Frontend` | fmt check, clippy `-D warnings`, `cargo test`; `npm ci`, `npm run build`, `npm test` |
| `release.yml` | push of tags `v*`, manual `workflow_dispatch` | `Build and publish Windows installer` | `npm ci`, frontend + Rust tests, `npx tauri build` (produces NSIS installer), uploads artifact, and on tags publishes a GitHub Release with `DevForge_<version>_x64-setup.exe` |

- Both workflows use `actions/checkout@v7`, `actions/setup-node@v7` (Node 22 with npm cache) and
  `Swatinem/rust-cache@v2`; `release.yml` declares `permissions: contents: write` so the built-in
  `GITHUB_TOKEN` can create the release.
- Linux Rust job installs `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev
  librsvg2-dev patchelf` before fmt/clippy/test.
- Cross-platform unit tests are platform-neutral (POSIX-style `/opt/...` paths joined with the
  host separator; genuinely Windows-only behaviour is gated with `#[cfg(windows)]`), so the Ubuntu
  job runs the applicable Rust suite (136 tests on Linux, 146 on Windows) without path failures.
  The Windows release job runs the Windows suite before packaging.
- Manual dispatch of `release.yml` builds and uploads the installer artifact without creating a
  release; pushing a `v*` tag (whose version matches `package.json`, `Cargo.toml` and
  `tauri.conf.json`) creates the GitHub Release.
- Code signing and auto-update remain future work (sections 10.4–10.5); the release workflow uses
  the unsigned NSIS build.

## 10.3 Installer Configuration

### Windows (NSIS)

```json
{
  "bundle": {
    "windows": {
      "nsis": {
        "installerIcon": "icons/icon.ico",
        "headerImage": "icons/header.bmp",
        "sidebarImage": "icons/sidebar.bmp",
        "installMode": "currentUser",
        "languages": ["English"],
        "displayLanguageSelector": false
      }
    }
  }
}
```

### macOS (DMG)

```json
{
  "bundle": {
    "macOS": {
      "dmg": {
        "appPosition": { "x": 180, "y": 170 },
        "applicationFolderPosition": { "x": 480, "y": 170 },
        "windowSize": { "width": 660, "height": 400 }
      }
    }
  }
}
```

### Linux (AppImage)

```json
{
  "bundle": {
    "linux": {
      "appimage": {
        "bundleMediaFramework": false
      }
    }
  }
}
```

## 10.4 Code Signing

### Windows
- Use Azure Key Vault or local certificate
- Sign with `signtool.exe`
- Tauri supports automatic signing

### macOS
- Use Apple Developer certificate
- Notarize with `xcrun notarytool`
- Tauri supports automatic notarization

### Linux
- GPG sign packages
- Publish to repository

## 10.5 Update Mechanism

### Tauri Updater

```json
{
  "plugins": {
    "updater": {
      "active": true,
      "endpoints": [
        "https://github.com/sajidullahkhan08/DevForge/releases/latest/download/latest.json"
      ],
      "dialog": true,
      "pubkey": "YOUR_PUBLIC_KEY"
    }
  }
}
```

### Update Flow
1. App checks for updates on startup
2. If update available, prompt user
3. Download update in background
4. Verify signature
5. Install on next restart

## 10.6 Release Checklist

### Pre-Release
- [ ] All tests pass on all platforms
- [ ] Version bumped in Cargo.toml and tauri.conf.json
- [ ] CHANGELOG.md updated
- [ ] Documentation updated
- [ ] Security audit clean

### Build
- [ ] Windows NSIS installer
- [ ] Windows MSI installer
- [ ] macOS DMG (x64)
- [ ] macOS DMG (arm64)
- [ ] Linux AppImage
- [ ] Linux DEB
- [ ] Linux RPM

### Post-Release
- [ ] GitHub release created
- [ ] Release notes published
- [ ] Update server configured
- [ ] Announcement posted
- [ ] Monitor for issues

## 10.7 Distribution Channels

### Primary
- GitHub Releases
- Project website

### Secondary
- Windows: Microsoft Store (future)
- macOS: Mac App Store (future)
- Linux: Snap Store, Flathub (future)

## 10.8 Monitoring

### Error Reporting
- Local crash logs (no telemetry)
- User-reported issues via GitHub

### Performance Monitoring
- Local performance metrics
- User feedback

### Update Analytics
- Download counts (GitHub releases)
- Version distribution (anonymous)