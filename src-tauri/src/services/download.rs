//! Streaming HTTPS download service with SHA-256 verification, retry and
//! progress reporting.

use futures::StreamExt;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;

use crate::error::{AppError, Result};
use crate::types::{normalize_checksum, DownloadProgress, DownloadRequest, DownloadResult};

/// Callback invoked with progress snapshots (~every 100ms).
pub type ProgressCallback = Arc<dyn Fn(DownloadProgress) + Send + Sync>;

/// Configuration for the HTTP client used by [`DownloadService`].
#[derive(Debug, Clone, Default)]
pub struct DownloadConfig {
    pub proxy_url: Option<String>,
    pub max_retries: u32,
    pub max_concurrent: usize,
}

impl DownloadConfig {
    pub fn new(proxy_url: Option<String>, max_concurrent: u8) -> Self {
        Self {
            proxy_url: proxy_url.filter(|p| !p.trim().is_empty()),
            max_retries: 2,
            max_concurrent: max_concurrent.clamp(1, 8) as usize,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadService {
    client: reqwest::Client,
    semaphore: Arc<Semaphore>,
    max_retries: u32,
}

impl DownloadService {
    /// Build a download service from configuration.
    pub fn new(config: DownloadConfig) -> Result<Self> {
        let mut builder = reqwest::Client::builder()
            .user_agent(format!("DevForge/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60));
        if let Some(proxy) = &config.proxy_url {
            builder = builder.proxy(
                reqwest::Proxy::all(proxy)
                    .map_err(|e| AppError::Network(format!("invalid proxy '{proxy}': {e}")))?,
            );
        }
        let client = builder
            .build()
            .map_err(|e| AppError::Network(format!("failed to build HTTP client: {e}")))?;
        Ok(Self {
            client,
            semaphore: Arc::new(Semaphore::new(config.max_concurrent.max(1))),
            max_retries: config.max_retries,
        })
    }

    /// Default service with system settings.
    pub fn with_defaults() -> Result<Self> {
        Self::new(DownloadConfig::default())
    }

    /// Download a file to disk, verifying size and checksum.
    ///
    /// Retries transient failures up to `max_retries` times. The destination
    /// is written via a temporary `.part` file and atomically renamed on
    /// success, so a partial download is never mistaken for a complete one.
    pub async fn download(
        &self,
        request: DownloadRequest,
        progress: Option<ProgressCallback>,
    ) -> Result<DownloadResult> {
        self.download_cancellable(request, progress, Arc::new(AtomicBool::new(false)))
            .await
    }

    /// Same as [`download`] but aborts promptly when `cancel` is set.
    pub async fn download_cancellable(
        &self,
        request: DownloadRequest,
        progress: Option<ProgressCallback>,
        cancel: Arc<AtomicBool>,
    ) -> Result<DownloadResult> {
        if !request.url.starts_with("https://") {
            return Err(AppError::Network("HTTPS is required for downloads".into()));
        }
        let _permit = self
            .semaphore
            .acquire()
            .await
            .map_err(|_| AppError::Other("download semaphore closed".into()))?;

        let mut attempt = 0u32;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled);
            }
            match self
                .download_once(&request, progress.clone(), &cancel)
                .await
            {
                Ok(result) => return Ok(result),
                Err(err) if should_retry(&err) && attempt < self.max_retries => {
                    attempt += 1;
                    tracing::warn!(
                        "download attempt {} failed for {}: {err}; retrying",
                        attempt,
                        request.url
                    );
                    tokio::time::sleep(Duration::from_millis(400 * u64::from(attempt))).await;
                }
                Err(err) => return Err(err),
            }
        }
    }

    async fn download_once(
        &self,
        request: &DownloadRequest,
        progress: Option<ProgressCallback>,
        cancel: &AtomicBool,
    ) -> Result<DownloadResult> {
        let start = Instant::now();
        if let Some(parent) = request.dest.parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent).await?;
            }
        }

        let mut http_request = self.client.get(&request.url);
        if request.url.starts_with("https://api.github.com/")
            && request.url.contains("/releases/assets/")
        {
            // Legacy catalogue entries point at the GitHub API asset endpoint,
            // which only returns the binary when octet-stream is requested.
            http_request = http_request.header(reqwest::header::ACCEPT, "application/octet-stream");
        }
        let response = http_request
            .send()
            .await
            .map_err(|e| AppError::Network(e.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(AppError::Network(format!(
                "server returned HTTP {} for {}",
                status.as_u16(),
                request.url
            )));
        }
        let total_bytes = response.content_length().or(request.expected_size);

        let part_path = part_file_path(&request.dest);
        let mut file = tokio::fs::File::create(&part_path).await?;
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);

        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(AppError::Cancelled);
            }
            let chunk = chunk.map_err(|e| AppError::Network(e.to_string()))?;
            file.write_all(&chunk).await?;
            hasher.update(&chunk);
            downloaded += chunk.len() as u64;

            if let Some(cb) = &progress {
                if last_emit.elapsed() >= Duration::from_millis(100) {
                    cb(make_progress(downloaded, total_bytes, start.elapsed()));
                    last_emit = Instant::now();
                }
            }
        }
        file.flush().await?;
        drop(file);

        if let Some(expected_size) = request.expected_size {
            if downloaded != expected_size {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(AppError::Network(format!(
                    "size mismatch: expected {expected_size} bytes, got {downloaded}"
                )));
            }
        }

        let checksum = hex::encode(hasher.finalize());
        if let Some(expected) = &request.expected_checksum {
            let expected = normalize_checksum(expected);
            if checksum != expected {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(AppError::ChecksumMismatch {
                    expected,
                    actual: checksum,
                });
            }
        }
        tokio::fs::rename(&part_path, &request.dest).await?;
        if let Some(cb) = &progress {
            cb(make_progress(downloaded, Some(downloaded), start.elapsed()));
        }

        Ok(DownloadResult {
            path: request.dest.clone(),
            size_bytes: downloaded,
            checksum,
            duration_ms: start.elapsed().as_millis() as u64,
        })
    }

    /// Download several files concurrently (bounded by the semaphore).
    pub async fn download_all(
        &self,
        requests: Vec<DownloadRequest>,
        progress: Option<Arc<dyn Fn(usize, DownloadProgress) + Send + Sync>>,
    ) -> Vec<Result<DownloadResult>> {
        let futures = requests.into_iter().enumerate().map(|(idx, request)| {
            let this = self.clone();
            let cb = progress.as_ref().map(|outer| {
                let outer = outer.clone();
                Arc::new(move |p: DownloadProgress| outer(idx, p)) as ProgressCallback
            });
            async move { this.download(request, cb).await }
        });
        futures::future::join_all(futures).await
    }
}

fn part_file_path(dest: &Path) -> std::path::PathBuf {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "download".into());
    name.push(".part");
    dest.with_file_name(name)
}

fn make_progress(downloaded: u64, total: Option<u64>, elapsed: Duration) -> DownloadProgress {
    let seconds = elapsed.as_secs_f64().max(0.001);
    let speed = downloaded as f64 / seconds;
    let percent = total
        .filter(|t| *t > 0)
        .map(|t| ((downloaded as f64 / t as f64) * 100.0).min(100.0) as f32)
        .unwrap_or(0.0);
    let eta = total.and_then(|t| {
        if downloaded >= t {
            Some(0)
        } else if speed > 0.0 {
            Some(((t - downloaded) as f64 / speed) as u64)
        } else {
            None
        }
    });
    DownloadProgress {
        downloaded_bytes: downloaded,
        total_bytes: total,
        percent,
        speed_bytes_per_sec: speed,
        eta_seconds: eta,
    }
}

fn should_retry(err: &AppError) -> bool {
    matches!(
        err,
        AppError::Network(_) | AppError::Io(_) | AppError::Http(_)
    )
}

/// Compute the lowercase hex SHA-256 checksum of a file (used for cache checks
/// and tests).
pub async fn sha256_file(path: &Path) -> Result<String> {
    use tokio::io::AsyncReadExt;
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn rejects_non_https_urls() {
        let svc = DownloadService::with_defaults().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt
            .block_on(svc.download(
                DownloadRequest {
                    url: "http://example.com/file.zip".into(),
                    dest: dir.path().join("file.zip"),
                    expected_checksum: None,
                    expected_size: None,
                },
                None,
            ))
            .unwrap_err();
        assert!(matches!(err, AppError::Network(_)));
        assert!(!dir.path().join("file.zip").exists());
    }

    #[test]
    fn rejects_file_urls() {
        let svc = DownloadService::with_defaults().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt
            .block_on(svc.download(
                DownloadRequest {
                    url: "file:///etc/passwd".into(),
                    dest: dir.path().join("x"),
                    expected_checksum: None,
                    expected_size: None,
                },
                None,
            ))
            .unwrap_err();
        assert!(matches!(err, AppError::Network(_)));
    }

    #[test]
    fn progress_math() {
        let p = make_progress(50, Some(200), Duration::from_secs(2));
        assert!((p.percent - 25.0).abs() < 0.01);
        assert!((p.speed_bytes_per_sec - 25.0).abs() < 0.01);
        assert_eq!(p.eta_seconds, Some(6));
        let p = make_progress(10, None, Duration::from_secs(1));
        assert_eq!(p.percent, 0.0);
        assert_eq!(p.eta_seconds, None);
        let p = make_progress(200, Some(200), Duration::from_secs(1));
        assert_eq!(p.percent, 100.0);
        assert_eq!(p.eta_seconds, Some(0));
    }

    #[test]
    fn part_file_naming() {
        assert_eq!(
            part_file_path(Path::new("C:/tmp/a.zip")),
            Path::new("C:/tmp/a.zip.part")
        );
    }

    #[test]
    fn sha256_file_matches_known_vector() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hello.txt");
        std::fs::write(&path, b"abc").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let hash = rt.block_on(sha256_file(&path)).unwrap();
        assert_eq!(
            hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn config_clamps_concurrency() {
        let cfg = DownloadConfig::new(Some("  ".into()), 0);
        assert!(cfg.proxy_url.is_none());
        assert_eq!(cfg.max_concurrent, 1);
        let cfg = DownloadConfig::new(Some("http://127.0.0.1:8080".into()), 99);
        assert_eq!(cfg.max_concurrent, 8);
    }

    #[test]
    fn progress_callback_can_be_shared() {
        let seen: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        let cb: ProgressCallback = Arc::new(move |p| seen2.lock().unwrap().push(p.percent));
        cb(make_progress(1, Some(2), Duration::from_millis(10)));
        assert_eq!(seen.lock().unwrap().len(), 1);
    }
}
