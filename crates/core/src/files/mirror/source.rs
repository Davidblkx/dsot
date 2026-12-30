//! Sources that are given up for the rest of a sweep once they are gone.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::{MirrorMonitor, MirrorPeer};
use crate::config::StorageMode;
use crate::error::{DsotError, Result};
use crate::files::{BlobCache, BoxFuture, FileBackend, S3Backend, StorageHealth};
use crate::model::{AudioAsset, BackendKind};

/// A full disk makes every file fail. After this many it is not worth to
/// download more, while a few odd files must not stop the others.
const MAX_WRITE_FAILURES: usize = 3;

/// What went wrong during a sweep.
#[derive(Debug, Clone)]
pub(super) struct Trouble {
    write_failures: Arc<AtomicUsize>,
    monitor: MirrorMonitor,
}

impl Trouble {
    pub(super) fn new(monitor: MirrorMonitor) -> Self {
        Self {
            write_failures: Arc::default(),
            monitor,
        }
    }

    pub(super) fn cannot_write(&self) {
        self.write_failures.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn is_hopeless(&self) -> bool {
        self.write_failures.load(Ordering::Relaxed) >= MAX_WRITE_FAILURES
    }

    /// Another storage may have more luck.
    pub(super) fn reset_failures(&self) {
        self.write_failures.store(0, Ordering::Relaxed);
    }
}

/// Another backend, until it fails to respond.
#[derive(Debug)]
pub(super) struct SweepSource {
    inner: Arc<dyn FileBackend>,
    /// Name to report if a device is gone.
    device: Option<String>,
    gone: AtomicBool,
    trouble: Trouble,
}

impl SweepSource {
    pub(super) fn peer(peer: MirrorPeer, trouble: Trouble) -> Arc<dyn FileBackend> {
        Arc::new(Self::new(peer.files, Some(peer.name), trouble))
    }

    pub(super) fn cloud(backend: Arc<S3Backend>, trouble: Trouble) -> Arc<dyn FileBackend> {
        Arc::new(Self::new(backend, None, trouble))
    }

    fn new(inner: Arc<dyn FileBackend>, device: Option<String>, trouble: Trouble) -> Self {
        Self {
            inner,
            device,
            gone: AtomicBool::new(false),
            trouble,
        }
    }

    fn is_gone(&self) -> bool {
        self.gone.load(Ordering::Relaxed)
    }

    fn give_up(&self) {
        let was_gone = self.gone.swap(true, Ordering::Relaxed);
        if let Some(device) = self.device.as_ref().filter(|_| !was_gone) {
            self.trouble.monitor.lost_peer(device);
        }
    }

    fn skipped(&self) -> DsotError {
        DsotError::StorageUnavailable {
            name: self.device.as_deref().unwrap_or(self.name()).to_string(),
            reason: "it did not respond before".to_string(),
        }
    }

    async fn check(&self) -> StorageHealth {
        if self.is_gone() {
            return StorageHealth::unavailable(self.skipped().to_string());
        }
        let health = self.inner.health().await;
        if !health.is_available() {
            self.give_up();
        }
        health
    }

    async fn download(
        &self,
        asset: &AudioAsset,
        locator: &str,
        cache: &BlobCache,
    ) -> Result<PathBuf> {
        if self.is_gone() {
            return Err(self.skipped());
        }
        let result = self.inner.download_to_cache(asset, locator, cache).await;
        match &result {
            Err(
                DsotError::Network(_)
                | DsotError::UnauthorizedPeer(_)
                | DsotError::StorageUnavailable { .. },
            ) => self.give_up(),
            Err(DsotError::Io { .. }) => self.trouble.cannot_write(),
            _ => {}
        }
        result
    }
}

impl FileBackend for SweepSource {
    fn kind(&self) -> BackendKind {
        self.inner.kind()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn priority(&self) -> u16 {
        self.inner.priority()
    }

    fn mode(&self) -> StorageMode {
        self.inner.mode()
    }

    fn health(&self) -> BoxFuture<'_, StorageHealth> {
        Box::pin(self.check())
    }

    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<bool>> {
        self.inner.exists(locator)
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
        self.inner.upload_from_path(asset, path)
    }

    fn delete<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<()>> {
        self.inner.delete(locator)
    }
}
