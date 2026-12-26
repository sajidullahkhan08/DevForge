# 04. Technology Stack

## 4.1 Backend (Rust)

### Core Dependencies

```toml
[dependencies]
# Tauri framework
tauri = { version = "2", features = ["tray-icon", "devtools"] }
tauri-plugin-shell = "2"
tauri-plugin-fs = "2"
tauri-plugin-http = "2"
tauri-plugin-notification = "2"
tauri-plugin-dialog = "2"

# Async runtime
tokio = { version = "1", features = ["full"] }

# Serialization
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# Error handling
thiserror = "1"
anyhow = "1"

# Logging
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }

# HTTP client
reqwest = { version = "0.12", features = ["json", "stream", "rustls-tls"] }

# Database
rusqlite = { version = "0.31", features = ["bundled", "chrono"] }

# Version comparison
semver = "1"

# ZIP extraction
miniz_oxide = "0.7"
zip = "0.6"

# Utilities
which = "6"
url = "2"
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4", "serde"] }
dirs = "5"
sha2 = "0.10"
hex = "0.4"
regex = "1"
futures = "0.3"
async-trait = "0.1"
```

### Platform-Specific Dependencies

```toml
[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = [
    "Win32_Foundation",
    "Win32_Registry",
    "Win32_System_Services",
    "Win32_System_Environment",
    "Win32_Security",
    "Win32_UI_Shell",
] }

[target.'cfg(target_os = "macos")'.dependencies]
macos-sys = "0.3"
cocoa = "0.25"
core-foundation = "0.9"

[target.'cfg(target_os = "linux")'.dependencies]
linux-sys = "0.1"
dbus = "0.9"
```

### Development Dependencies

```toml
[dev-dependencies]
tokio-test = "0.4"
mockall = "0.12"
tempfile = "3"
criterion = "0.5"
```

## 4.2 Frontend (TypeScript/React)

### Core Dependencies

```json
{
  "dependencies": {
    "react": "^19.0.0",
    "react-dom": "^19.0.0",
    "react-router-dom": "^7.0.0",
    "@tanstack/react-query": "^5.0.0",
    "zustand": "^5.0.0",
    "@tauri-apps/api": "^2.0.0",
    "@tauri-apps/plugin-shell": "^2.0.0",
    "@tauri-apps/plugin-fs": "^2.0.0",
    "@tauri-apps/plugin-http": "^2.0.0",
    "@tauri-apps/plugin-notification": "^2.0.0",
    "@tauri-apps/plugin-dialog": "^2.0.0",
    "tailwindcss": "^3.4.0",
    "class-variance-authority": "^0.7.0",
    "clsx": "^2.0.0",
    "tailwind-merge": "^2.0.0",
    "lucide-react": "^0.400.0",
    "recharts": "^2.12.0",
    "sonner": "^1.5.0",
    "radix-ui": "^1.0.0"
  },
  "devDependencies": {
    "typescript": "^5.5.0",
    "vite": "^5.0.0",
    "@vitejs/plugin-react": "^4.0.0",
    "vitest": "^1.0.0",
    "@testing-library/react": "^16.0.0",
    "eslint": "^9.0.0",
    "prettier": "^3.0.0"
  }
}
```

## 4.3 Crate Justification

### Why These Crates?

| Crate | Purpose | Why This One? |
|---|---|---|
| `tauri` | App framework | Native WebView, small binary, Rust backend |
| `tokio` | Async runtime | Industry standard, performant, well-documented |
| `serde` | Serialization | De facto standard, derive macros, zero-cost |
| `thiserror` | Error types | Clean error definitions, auto Display |
| `anyhow` | Error propagation | Easy error handling in app code |
| `tracing` | Logging | Structured logging, async-aware, spans |
| `reqwest` | HTTP | Most popular, async, streaming support |
| `rusqlite` | SQLite | Bundled SQLite, no system dependency |
| `semver` | Version comparison | Standard semver parsing, comparison |
| `miniz_oxide` | ZIP | Pure Rust, no C dependencies, safe |
| `which` | Command finding | Cross-platform, simple API |
| `windows` | Win32 API | Official Microsoft crate, comprehensive |
| `dirs` | Directories | Cross-platform standard dirs |
| `sha2` | Checksums | Standard SHA-256 implementation |
| `uuid` | IDs | Standard UUID generation |
| `chrono` | Dates | Standard date/time handling |

## 4.4 Dependency Minimization Strategy

### Target: < 50 Direct Dependencies

Current plan: ~35 direct dependencies (backend) + ~25 (frontend)

### Avoided Crates (and why)

| Avoided | Reason | Alternative |
|---|---|---|
| `diesel` | Heavy ORM, complex migrations | `rusqlite` + manual SQL |
| `sqlx` | Compile-time query checking overhead | `rusqlite` (simpler) |
| `actix-web` | Overkill for desktop app | Tauri commands |
| `rocket` | Web framework not needed | Tauri commands |
| `tokio-util` | Only needed for specific features | Add if needed |
| `futures` | Only needed for stream combinators | Add if needed |
| `bytes` | Only needed for byte manipulation | Add if needed |
| `pin-project` | Only needed for complex futures | Add if needed |

## 4.5 Build Configuration

### Cargo.toml Profile

```toml
[profile.release]
opt-level = 3
lto = true
codegen-units = 1
strip = true
panic = "abort"

[profile.dev]
opt-level = 0
debug = true

[profile.test]
opt-level = 1
```

### Tauri Configuration

```json
{
  "productName": "DevForge",
  "version": "2.0.0",
  "identifier": "com.devforge.desktop",
  "build": {
    "beforeDevCommand": "npm run dev",
    "beforeBuildCommand": "npm run build",
    "devUrl": "http://localhost:1420",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "title": "DevForge",
        "width": 1200,
        "height": 800,
        "minWidth": 1024,
        "minHeight": 768,
        "resizable": true,
        "fullscreen": false
      }
    ],
    "security": {
      "csp": "default-src 'self'; style-src 'self' 'unsafe-inline'"
    }
  },
  "bundle": {
    "active": true,
    "targets": ["nsis", "msi", "dmg", "appimage", "deb"],
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/icon.png"],
    "windows": {
      "nsis": {
        "installerIcon": "icons/icon.ico"
      }
    }
  }
}
```

## 4.6 Development Tools

### Required Tools
- **Rust**: 1.75+ (via rustup)
- **Node.js**: 20+ (for frontend)
- **Tauri CLI**: `cargo install tauri-cli`
- **Git**: For version control

### Recommended Tools
- **rust-analyzer**: VS Code extension
- **Clippy**: `rustup component add clippy`
- **Rustfmt**: `rustup component add rustfmt`
- **Cargo Audit**: `cargo install cargo-audit`
- **Cargo Watch**: `cargo install cargo-watch`

### Development Commands

```bash
# Setup
rustup default stable
cargo install tauri-cli
npm install

# Development
cargo tauri dev          # Start dev server with HMR

# Testing
cargo test               # Run Rust tests
npm test                 # Run frontend tests

# Linting
cargo clippy             # Rust linting
cargo fmt --check        # Rust formatting
npm run lint             # Frontend linting

# Building
cargo tauri build        # Production build

# Documentation
cargo doc --open         # Generate and open docs
```