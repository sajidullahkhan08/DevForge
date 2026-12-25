# 03. Architecture

## 3.1 High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    DevForge Rust Edition                          │
├─────────────────────────────────────────────────────────────────┤
│  Frontend (React + TypeScript)                                    │
│  └── Tauri WebView (WebView2/WKWebView/WebKit)                   │
│  └── Communicates via Tauri Commands (typed, compile-time)        │
├─────────────────────────────────────────────────────────────────┤
│  Backend (Rust)                                                   │
│  └── Tauri Core (window, tray, lifecycle, commands)               │
│  └── Service Layer (modular, trait-based)                         │
│  └── Platform Abstraction Layer (OS-specific impls)               │
│  └── Storage Layer (SQLite, JSON, file system)                    │
│  └── Async Runtime (Tokio) for concurrent operations              │
└─────────────────────────────────────────────────────────────────┘
```

## 3.2 Process Model

**Single Process Design** - No IPC overhead, no separate renderer process.

```
┌──────────────────────────────────────────────────────────────┐
│                    Single Rust Process                        │
├──────────────────────────────────────────────────────────────┤
│  Main Thread: Tauri Event Loop + WebView                     │
│  Worker Threads: Tokio Async Runtime                         │
│  └── Download tasks (concurrent)                             │
│  └── Installation tasks (serialized queue)                    │
│  └── Detection tasks (parallel)                               │
│  └── Verification tasks (parallel)                            │
└──────────────────────────────────────────────────────────────┘
```

## 3.3 Module Structure

```
devforge/
├── src-tauri/                    # Rust backend
│   ├── src/
│   │   ├── main.rs               # Entry point
│   │   ├── lib.rs                # Library root
│   │   ├── commands/             # Tauri commands (API surface)
│   │   │   ├── mod.rs
│   │   │   ├── discovery.rs
│   │   │   ├── install.rs
│   │   │   ├── detection.rs
│   │   │   ├── environment.rs
│   │   │   ├── queue.rs
│   │   │   ├── settings.rs
│   │   │   └── ...
│   │   ├── services/             # Business logic
│   │   │   ├── mod.rs
│   │   │   ├── discovery/
│   │   │   ├── install/
│   │   │   ├── detection/
│   │   │   ├── environment/
│   │   │   ├── verification/
│   │   │   ├── download/
│   │   │   ├── queue/
│   │   │   ├── projects/
│   │   │   ├── profiles/
│   │   │   └── dashboard/
│   │   ├── platform/             # OS abstraction
│   │   │   ├── mod.rs
│   │   │   ├── windows/
│   │   │   ├── macos/
│   │   │   └── linux/
│   │   ├── storage/              # Persistence
│   │   │   ├── mod.rs
│   │   │   ├── database.rs      # SQLite
│   │   │   ├── config.rs        # JSON config
│   │   │   └── cache.rs         # File cache
│   │   ├── types/                # Shared types
│   │   │   ├── mod.rs
│   │   │   ├── package.rs
│   │   │   ├── install.rs
│   │   │   ├── discovery.rs
│   │   │   └── ...
│   │   └── utils/                # Utilities
│   │       ├── mod.rs
│   │       ├── version.rs
│   │       ├── path.rs
│   │       └── error.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── src/                          # React frontend
│   ├── components/
│   ├── pages/
│   ├── hooks/
│   ├── store/
│   └── lib/
├── package.json
└── vite.config.ts
```

## 3.4 Service Layer Design

### Trait-Based Services

```rust
// Core service trait
trait Service: Send + Sync {
    fn name(&self) -> &'static str;
    async fn initialize(&mut self) -> Result<(), Error>;
    async fn shutdown(&mut self) -> Result<(), Error>;
}

// Service registry
struct ServiceRegistry {
    services: HashMap<String, Box<dyn Service>>,
}

impl ServiceRegistry {
    fn register<S: Service + 'static>(&mut self, service: S) {
        self.services.insert(service.name().to_string(), Box::new(service));
    }
    
    fn get<S: Service + 'static>(&self) -> Option<&S> {
        // Type-erased lookup with downcast
    }
}
```

### Service Dependencies

Instead of constructor injection with 5+ dependencies, use a context object:

```rust
struct AppContext {
    db: Arc<Database>,
    config: Arc<Config>,
    logger: Arc<Logger>,
    http: Arc<HttpClient>,
    platform: Arc<dyn Platform>,
}

// Services receive context, not individual deps
struct DiscoveryService {
    ctx: Arc<AppContext>,
}

impl DiscoveryService {
    fn new(ctx: Arc<AppContext>) -> Self {
        Self { ctx }
    }
}
```

## 3.5 Platform Abstraction Layer

```rust
// Platform trait - OS-specific implementations
trait Platform: Send + Sync {
    // Registry/Package management
    fn list_installed_packages(&self) -> Result<Vec<PackageInfo>, Error>;
    fn install_package(&self, spec: &PackageSpec) -> Result<InstallResult, Error>;
    fn uninstall_package(&self, id: &str) -> Result<(), Error>;
    
    // Environment
    fn get_env_var(&self, name: &str, scope: Scope) -> Result<Option<String>, Error>;
    fn set_env_var(&self, name: &str, value: &str, scope: Scope) -> Result<(), Error>;
    fn remove_env_var(&self, name: &str, scope: Scope) -> Result<(), Error>;
    fn get_path(&self, scope: Scope) -> Result<Vec<String>, Error>;
    fn set_path(&self, entries: &[String], scope: Scope) -> Result<(), Error>;
    
    // Detection
    fn detect_command(&self, name: &str) -> Result<Option<CommandInfo>, Error>;
    fn detect_service(&self, name: &str) -> Result<Option<ServiceInfo>, Error>;
    fn detect_registry_entry(&self, key: &str) -> Result<Option<RegistryEntry>, Error>;
    
    // System
    fn get_arch(&self) -> Architecture;
    fn get_os_version(&self) -> OsVersion;
    fn is_admin(&self) -> bool;
    fn request_admin(&self) -> Result<(), Error>;
}

// Windows implementation
struct WindowsPlatform;

// macOS implementation  
struct MacosPlatform;

// Linux implementation
struct LinuxPlatform;
```

## 3.6 Storage Layer

### Storage Strategy

| Data Type | Storage | Rationale |
|---|---|---|
| Configuration | JSON file | Simple, human-readable, no DB needed |
| Installation state | SQLite | Relational queries, transactions |
| Detection cache | In-memory + file | Fast access, rebuild on change |
| Download cache | File system | Large binary data |
| Logs | Rolling files | Append-only, no query needed |
| Activity history | SQLite | Queryable, filterable |

### Database Schema (SQLite)

```sql
-- Installations
CREATE TABLE installations (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    version TEXT NOT NULL,
    method TEXT NOT NULL,
    source TEXT NOT NULL,
    install_dir TEXT,
    detected_version TEXT,
    available_version TEXT,
    verification_status TEXT NOT NULL,
    env_status TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1,
    installed_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Verification runs
CREATE TABLE verification_runs (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    run_at TEXT NOT NULL,
    outcome TEXT NOT NULL,
    checks TEXT NOT NULL, -- JSON array
    FOREIGN KEY (package_id) REFERENCES installations(package_id)
);

-- Activity log
CREATE TABLE activities (
    id TEXT PRIMARY KEY,
    type TEXT NOT NULL,
    level TEXT NOT NULL,
    title TEXT NOT NULL,
    message TEXT,
    package_id TEXT,
    created_at TEXT NOT NULL
);

-- Queue state
CREATE TABLE queue_items (
    id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    version TEXT,
    state TEXT NOT NULL,
    position INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
```

## 3.7 Async Architecture

### Tokio Runtime

```rust
// Main entry point
#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::init();
    
    // Initialize app context
    let ctx = Arc::new(AppContext::new().await.unwrap());
    
    // Initialize services
    let mut registry = ServiceRegistry::new();
    registry.register(DiscoveryService::new(ctx.clone()));
    registry.register(InstallService::new(ctx.clone()));
    // ... register all services
    
    // Initialize all services
    registry.initialize_all().await.unwrap();
    
    // Start Tauri
    tauri::Builder::default()
        .manage(ctx)
        .manage(registry)
        .invoke_handler(tauri::generate_handler![
            discovery_search,
            install_package,
            // ... all commands
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

### Concurrency Patterns

```rust
// Downloads: concurrent with semaphore
async fn download_all(urls: Vec<String>) -> Result<Vec<DownloadResult>, Error> {
    let semaphore = Arc::new(Semaphore::new(3)); // max 3 concurrent
    
    let tasks: Vec<_> = urls.into_iter().map(|url| {
        let sem = semaphore.clone();
        tokio::spawn(async move {
            let _permit = sem.acquire().await.unwrap();
            download_file(&url).await
        })
    }).collect();
    
    // Wait for all
    let results = futures::future::join_all(tasks).await;
    Ok(results.into_iter().filter_map(|r| r.ok()).collect())
}

// Installation: serialized queue
struct InstallQueue {
    tx: mpsc::Sender<InstallTask>,
    rx: mpsc::Receiver<InstallTask>,
}

impl InstallQueue {
    async fn run(&mut self) {
        while let Some(task) = self.rx.recv().await {
            // Process one at a time
            match process_install(task).await {
                Ok(result) => task.respond(result),
                Err(e) => task.respond_error(e),
            }
        }
    }
}
```

## 3.8 Tauri Commands (API Surface)

```rust
// commands/discovery.rs
#[tauri::command]
async fn discovery_search(
    query: String,
    ctx: State<'_, Arc<AppContext>>,
) -> Result<DiscoverySearchResponse, String> {
    let discovery = ctx.discovery_service();
    discovery.search(&query).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn discovery_refresh(
    ctx: State<'_, Arc<AppContext>>,
) -> Result<DiscoveryRefreshResult, String> {
    let discovery = ctx.discovery_service();
    discovery.refresh().await.map_err(|e| e.to_string())
}

// commands/install.rs
#[tauri::command]
async fn install_plan(
    requests: Vec<InstallRequest>,
    ctx: State<'_, Arc<AppContext>>,
) -> Result<InstallationPlan, String> {
    let installer = ctx.install_service();
    installer.plan(requests).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_execute(
    plan_id: String,
    ctx: State<'_, Arc<AppContext>>,
) -> Result<InstallResult, String> {
    let installer = ctx.install_service();
    installer.execute(&plan_id).await.map_err(|e| e.to_string())
}
```

## 3.9 Error Handling

### Error Types

```rust
// Custom error type
#[derive(Debug, thiserror::Error)]
pub enum DevForgeError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    
    #[error("Platform error: {0}")]
    Platform(String),
    
    #[error("Validation error: {0}")]
    Validation(String),
    
    #[error("Not found: {0}")]
    NotFound(String),
    
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    
    #[error("Network error: {0}")]
    Network(String),
    
    #[error("Checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    
    #[error("Installation failed: {0}")]
    InstallationFailed(String),
    
    #[error("Verification failed: {0}")]
    VerificationFailed(String),
}

// Result type alias
pub type Result<T> = std::result::Result<T, DevForgeError>;
```

### Error Propagation

```rust
// Use ? operator for clean error propagation
async fn install_package(id: &str) -> Result<InstallResult> {
    let pkg = registry.get(id).ok_or(DevForgeError::NotFound(id.to_string()))?;
    let plan = planner.plan(&[pkg]).await?;
    let result = executor.execute(plan).await?;
    Ok(result)
}
```

## 3.10 Frontend Architecture

### React + Tauri Integration

```typescript
// Frontend calls Rust commands via Tauri
import { invoke } from '@tauri-apps/api/core';

// Typed command invocation
async function searchPackages(query: string): Promise<DiscoverySearchResponse> {
    return invoke('discovery_search', { query });
}

// React Query for data fetching
const { data, isLoading } = useQuery({
    queryKey: ['discovery', query],
    queryFn: () => searchPackages(query),
});
```

### State Management

```typescript
// Zustand store for UI state
interface AppStore {
    theme: 'dark' | 'light' | 'system';
    currentPage: string;
    sidebarCollapsed: boolean;
    // ...
}

// React Query for server state (Rust backend)
// No need for complex state management - backend is source of truth
```

## 3.11 Security Architecture

### Principles
1. **No Arbitrary Shell Execution**: All commands from validated definitions
2. **HTTPS-Only Downloads**: No HTTP allowed
3. **Checksum Verification**: SHA-256 mandatory for all downloads
4. **Archive Safety**: No traversal, symlinks, or encrypted entries
5. **Least Privilege**: Run with user permissions, request admin only when needed
6. **No Telemetry**: No data leaves the machine

### Tauri Security
- CSP (Content Security Policy) enabled
- No remote code execution
- Sandboxed WebView
- Capability-based permissions (Tauri 2.x)

## 3.12 Performance Optimizations

### Startup Optimization
1. **Lazy Loading**: Load services on demand
2. **Parallel Initialization**: Initialize independent services concurrently
3. **Cache Warming**: Pre-load frequently accessed data
4. **Minimal Dependencies**: Keep dependency count low

### Runtime Optimization
1. **Async Everywhere**: Non-blocking I/O
2. **Connection Pooling**: Reuse HTTP connections
3. **Caching**: In-memory cache for frequent queries
4. **Batching**: Batch database operations
5. **Streaming**: Stream large downloads, don't buffer

### Memory Optimization
1. **Arc for Sharing**: Share immutable data
2. **Drop Early**: Release resources when done
3. **Streaming Processing**: Process data in chunks
4. **No Global State**: Minimize static allocations