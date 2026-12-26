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
- The CI workflow below is a template and has not been added to the repository yet; builds are
  currently produced locally on Windows with the MSVC toolchain. The updater plugin/signing steps
  below remain future work (not enabled in `tauri.conf.json`).
- Release checklist for this phase: tests and lint pass on Windows, version 2.0.0 is consistent
  across `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, changelog and
  context docs are updated, and the NSIS installer is produced locally.
- Actual outputs (2026-12-26): `devforge.exe` 11.05 MB; `DevForge_2.0.0_x64-setup.exe` 3.98 MiB
  in `src-tauri/target/release/bundle/nsis/`.
- Smoke test (2026-12-26): the release exe was started with `DEVFORGE_DATA_DIR` pointing at an
  empty temp directory; it stayed alive for 8 seconds at ~23-31 MB working set across runs and created
  `config.json` plus `devforge.db` (SQLite, WAL). The NSIS installer was not executed
  automatically (it writes to the user profile); install it manually to verify shortcuts and
  uninstall. The installer is unsigned, so SmartScreen will show an unknown-publisher prompt.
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

### GitHub Actions Workflow

```yaml
name: Build and Release

on:
  push:
    tags:
      - 'v*'
  workflow_dispatch:

jobs:
  build:
    strategy:
      matrix:
        include:
          - os: windows-latest
            target: x86_64-pc-windows-msvc
          - os: macos-latest
            target: x86_64-apple-darwin
          - os: macos-latest
            target: aarch64-apple-darwin
          - os: ubuntu-latest
            target: x86_64-unknown-linux-gnu
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}
      - uses: actions/setup-node@v4
        with:
          node-version: 20
      - run: npm ci
      - run: cargo tauri build --target ${{ matrix.target }}
      - uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.target }}
          path: target/${{ matrix.target }}/release/bundle/
```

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