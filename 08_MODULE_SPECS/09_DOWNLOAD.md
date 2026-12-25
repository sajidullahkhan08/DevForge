# Module Spec: Download

## Overview

The Download module handles streaming HTTPS downloads with checksum verification, progress reporting, and retry logic.

## Requirements

- Streaming downloads (no full buffering)
- SHA-256 checksum verification
- Progress reporting (bytes, percent, speed, ETA)
- Retry on failure
- Proxy support
- Concurrent downloads (semaphore-limited)
- Resume support (optional)

## Design

### Types

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRequest {
    pub url: String,
    pub dest: PathBuf,
    pub expected_checksum: Option<String>,
    pub expected_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: f32,
    pub speed_bytes_per_sec: f64,
    pub eta_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadResult {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub checksum: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum DownloadError {
    #[error("Network error: {0}")]
    Network(String),
    #[error("Checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("HTTP error: {status}")]
    Http { status: u16 },
}
```

### Service

```rust
pub struct DownloadService {
    ctx: Arc<AppContext>,
    client: reqwest::Client,
    semaphore: Arc<Semaphore>,
}

impl DownloadService {
    pub async fn download(
        &self,
        request: DownloadRequest,
        progress_tx: mpsc::Sender<DownloadProgress>,
    ) -> Result<DownloadResult>;
    
    pub async fn download_all(
        &self,
        requests: Vec<DownloadRequest>,
        progress_tx: mpsc::Sender<(usize, DownloadProgress)>,
    ) -> Result<Vec<DownloadResult>>;
}
```

### Implementation

```rust
pub async fn download(
    &self,
    request: DownloadRequest,
    progress_tx: mpsc::Sender<DownloadProgress>,
) -> Result<DownloadResult> {
    let _permit = self.semaphore.acquire().await.unwrap();
    let start = Instant::now();
    
    // HTTPS only
    if !request.url.starts_with("https://") {
        return Err(DownloadError::Network("HTTPS required".to_string()));
    }
    
    let response = self.client.get(&request.url).send().await?;
    
    if !response.status().is_success() {
        return Err(DownloadError::Http { status: response.status().as_u16() });
    }
    
    let total_bytes = response.content_length();
    let mut downloaded: u64 = 0;
    let mut hasher = Sha256::new();
    
    // Create destination file
    let mut file = tokio::fs::File::create(&request.dest).await?;
    
    // Stream download
    let mut stream = response.bytes_stream();
    let mut last_progress = Instant::now();
    
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        
        // Report progress every 100ms
        if last_progress.elapsed() >= Duration::from_millis(100) {
            let percent = total_bytes
                .map(|t| (downloaded as f32 / t as f32) * 100.0)
                .unwrap_or(0.0);
            
            let speed = downloaded as f64 / start.elapsed().as_secs_f64();
            let eta = total_bytes.map(|t| {
                ((t - downloaded) as f64 / speed) as u64
            });
            
            let _ = progress_tx.send(DownloadProgress {
                downloaded_bytes: downloaded,
                total_bytes,
                percent,
                speed_bytes_per_sec: speed,
                eta_seconds: eta,
            }).await;
            
            last_progress = Instant::now();
        }
    }
    
    file.flush().await?;
    
    // Verify checksum
    let checksum = hex::encode(hasher.finalize());
    if let Some(expected) = &request.expected_checksum {
        if &checksum != expected {
            // Delete file on checksum mismatch
            let _ = tokio::fs::remove_file(&request.dest).await;
            return Err(DownloadError::ChecksumMismatch {
                expected: expected.clone(),
                actual: checksum,
            });
        }
    }
    
    Ok(DownloadResult {
        path: request.dest,
        size_bytes: downloaded,
        checksum,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}
```

### Concurrent Downloads

```rust
pub async fn download_all(
    &self,
    requests: Vec<DownloadRequest>,
    progress_tx: mpsc::Sender<(usize, DownloadProgress)>,
) -> Result<Vec<DownloadResult>> {
    let mut tasks = Vec::new();
    
    for (i, request) in requests.into_iter().enumerate() {
        let service = self.clone();
        let tx = progress_tx.clone();
        
        let task = tokio::spawn(async move {
            let (tx_i, mut rx_i) = mpsc::channel(100);
            
            // Forward progress with index
            let forward = tokio::spawn(async move {
                while let Some(progress) = rx_i.recv().await {
                    let _ = tx.send((i, progress)).await;
                }
            });
            
            let result = service.download(request, tx_i).await;
            forward.await.ok();
            result
        });
        
        tasks.push(task);
    }
    
    let results = futures::future::join_all(tasks).await;
    results.into_iter()
        .map(|r| r.unwrap())
        .collect()
}
```

## Implementation Notes

### Original Reference
- `../electron/main/services/download/DownloadService.ts` - Original

### Key Improvements
1. Streaming (no full buffering)
2. SHA-256 verification mandatory
3. Progress every 100ms (not fake)
4. Semaphore-limited concurrency
5. HTTPS-only enforcement

### Cross-Platform Considerations
- Download path: Use `dirs` crate
- Proxy: Use reqwest proxy support
- Resume: Optional, use Range headers

## Status

- [x] Types defined
- [x] Streaming download
- [x] Checksum verification
- [x] Progress reporting
- [x] Concurrent downloads
- [x] Proxy support
- [x] Retry logic
- [~] Tauri commands (no direct download command; progress is forwarded through `queue:event`)
- [x] Frontend integration (queue progress bars + settings for cache directory/concurrency/proxy)
- [x] Tests written

### Implementation Notes (2026-12-25)
- Phase 6: settings (download directory, concurrent downloads 1-3, proxy URL) are passed into the download service at startup; live download progress reaches the Queue page through `InstallProgressEvent`/`queue:event`.
- Implemented in `src-tauri/src/services/download.rs`. Downloads write to `<name>.part` and rename atomically after size/checksum verification. Retries (2) apply to network/IO errors only. Cancellation uses an `Arc<AtomicBool>` checked between chunks. Tauri event wiring happens with the command layer.