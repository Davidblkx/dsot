//! S3-compatible object storage: AWS S3, Backblaze B2, Cloudflare R2, MinIO.

mod request;
mod sigv4;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use data_encoding::HEXLOWER;
use reqwest::{Client, Method, StatusCode};
use sha2::{Digest, Sha256};
use tokio::time::timeout;

use super::backend::{BoxFuture, FileBackend, require_managed};
use super::volume::blocking;
use super::{BandwidthLimiter, BlobCache, StorageHealth, hash};
use crate::config::{MAX_MIRROR_CONCURRENT, S3BackendConfig, StorageConfig, StorageMode};
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, BackendKind};
use request::{Payload, describe};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest silence tolerated from the server.
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Uploads slower than this are considered stuck.
const MIN_UPLOAD_BYTES_PER_SEC: u64 = 16 * 1024;

/// Highest value of `storage.mirror_max_concurrent`.
const MAX_PARALLEL_UPLOADS: u32 = 8;
const _: () = assert!(MAX_PARALLEL_UPLOADS as usize == MAX_MIRROR_CONCURRENT);

/// One bucket. Objects are named after their content.
#[derive(Debug, Clone)]
pub struct S3Backend {
    name: String,
    config: S3BackendConfig,
    client: Client,
    limiter: BandwidthLimiter,
}

/// Every backend configured in `[storage.s3]`.
pub fn build_s3_backends(config: &StorageConfig) -> Result<Vec<Arc<S3Backend>>> {
    config
        .s3
        .iter()
        .map(|(name, config)| S3Backend::new(name, config.clone()).map(Arc::new))
        .collect()
}

struct Sha256Writer(Sha256);

impl std::io::Write for Sha256Writer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl S3Backend {
    pub fn new(name: &str, config: S3BackendConfig) -> Result<Self> {
        let client = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            // Signatures are only valid for the original address.
            .redirect(reqwest::redirect::Policy::none())
            .build();
        Ok(Self {
            client: client.map_err(|error| backend_error(name, describe(&error)))?,
            name: name.to_string(),
            config,
            limiter: BandwidthLimiter::default(),
        })
    }

    /// Slow down uploads.
    pub(super) fn limited_by(self, limiter: BandwidthLimiter) -> Self {
        Self { limiter, ..self }
    }

    /// `<prefix>/<aa>/<blake3>`
    pub fn object_key(&self, blake3: &str) -> Result<String> {
        hash::check(blake3)?;
        let prefix = self.config.prefix.as_deref().unwrap_or_default();
        let prefix = prefix.trim_matches('/');
        let separator = if prefix.is_empty() { "" } else { "/" };
        Ok(format!("{prefix}{separator}{}/{blake3}", &blake3[..2]))
    }

    async fn check_health(&self) -> StorageHealth {
        // Any answer but these means that the bucket is there; keys limited to
        // reading and writing objects get a 403.
        let response = self.send(Method::HEAD, "", None, CONNECT_TIMEOUT).await;
        match response.map(|response| response.status()) {
            Ok(StatusCode::NOT_FOUND) => {
                let bucket = &self.config.bucket;
                StorageHealth::unavailable(format!("bucket \"{bucket}\" does not exist"))
            }
            Ok(status) if status.is_server_error() => {
                StorageHealth::unavailable(format!("the server answered {status}"))
            }
            Ok(_) => StorageHealth::Available,
            Err(DsotError::StorageUnavailable { reason, .. }) => StorageHealth::unavailable(reason),
            Err(DsotError::Backend { message, .. }) => StorageHealth::unavailable(message),
            Err(error) => StorageHealth::unavailable(error.to_string()),
        }
    }

    /// Size of an object, if it exists.
    async fn size_of(&self, key: &str) -> Result<Option<u64>> {
        let response = self.send(Method::HEAD, key, None, IDLE_TIMEOUT).await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let response = self.expect_success("HEAD", response).await?;
        // Not `content_length()`, which is about the (empty) body.
        let size = response.headers().get("content-length");
        let size = size.and_then(|size| size.to_str().ok()?.parse().ok());
        Ok(Some(size.unwrap_or(0)))
    }

    async fn download(&self, asset: &AudioAsset, key: &str, cache: &BlobCache) -> Result<PathBuf> {
        let response = self.send(Method::GET, key, None, IDLE_TIMEOUT).await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Err(DsotError::BlobNotAvailable {
                blake3: asset.blake3.clone(),
                reason: format!("storage \"{}\" no longer has it", self.name),
            });
        }
        let mut response = self.expect_success("GET", response).await?;
        let mut writer = cache.writer(&asset.blake3, asset.byte_size).await?;
        loop {
            let chunk = timeout(IDLE_TIMEOUT, response.chunk())
                .await
                .map_err(|_| self.error("the server stopped sending".to_string()))?
                .map_err(|error| self.error(describe(&error)))?;
            match chunk {
                Some(bytes) => writer.write(&bytes).await?,
                None => return writer.finish().await,
            }
        }
    }

    async fn upload(&self, asset: &AudioAsset, path: &Path) -> Result<String> {
        require_managed(&self.name, self.config.mode)?;
        let key = self.object_key(&asset.blake3)?;
        // Another device may have uploaded it already.
        if self.size_of(&key).await? == Some(asset.byte_size) {
            return Ok(key);
        }
        let (source, blake3) = (path.to_path_buf(), asset.blake3.clone());
        let sha256 = blocking(move || {
            let mut sha256 = Sha256Writer(Sha256::new());
            hash::expect(&blake3, hash::copy_hashing(&source, &mut sha256)?)?;
            Ok(HEXLOWER.encode(&sha256.0.finalize()))
        })
        .await?;
        let file = tokio::fs::File::open(path)
            .await
            .map_err(DsotError::io(path))?;
        let payload = Payload {
            sha256,
            size: asset.byte_size,
            body: request::file_body(file, self.limiter.clone()),
        };
        let limit = asset.byte_size / MIN_UPLOAD_BYTES_PER_SEC;
        // Others that are mirrored at the same time take their share.
        let slowed = self.limiter.time_for(asset.byte_size);
        let slowed = slowed.saturating_mul(MAX_PARALLEL_UPLOADS);
        let limit = slowed.saturating_add(IDLE_TIMEOUT + Duration::from_secs(limit));
        let response = self.send(Method::PUT, &key, Some(payload), limit).await?;
        self.expect_success("PUT", response).await?;
        Ok(key)
    }

    async fn remove(&self, key: &str) -> Result<()> {
        require_managed(&self.name, self.config.mode)?;
        let response = self.send(Method::DELETE, key, None, IDLE_TIMEOUT).await?;
        if response.status() != StatusCode::NOT_FOUND {
            self.expect_success("DELETE", response).await?;
        }
        Ok(())
    }
}

fn backend_error(name: &str, message: String) -> DsotError {
    DsotError::Backend {
        name: name.to_string(),
        message,
    }
}

impl FileBackend for S3Backend {
    fn kind(&self) -> BackendKind {
        BackendKind::S3
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> u16 {
        self.config.priority
    }

    fn mode(&self) -> StorageMode {
        self.config.mode
    }

    fn health(&self) -> BoxFuture<'_, StorageHealth> {
        Box::pin(self.check_health())
    }

    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move { Ok(self.size_of(locator).await?.is_some()) })
    }

    fn download_to_cache<'a>(
        &'a self,
        asset: &'a AudioAsset,
        locator: &'a str,
        cache: &'a BlobCache,
    ) -> BoxFuture<'a, Result<PathBuf>> {
        Box::pin(self.download(asset, locator, cache))
    }

    fn upload_from_path<'a>(
        &'a self,
        asset: &'a AudioAsset,
        path: &'a Path,
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(self.upload(asset, path))
    }

    fn delete<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.remove(locator))
    }
}
