//! An in-memory backend whose behaviour tests can change.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use dsot_core::DsotError;
use dsot_core::config::StorageMode;
use dsot_core::files::{BlobCache, BoxFuture, FileBackend, StorageHealth};
use dsot_core::model::{AudioAsset, BackendKind};

#[derive(Debug)]
pub struct FakeBackend {
    pub name: String,
    pub priority: u16,
    pub mode: StorageMode,
    pub health: StorageHealth,
    pub blobs: Mutex<BTreeMap<String, Vec<u8>>>,
    pub downloads: AtomicUsize,
}

impl FakeBackend {
    pub fn new(name: &str, priority: u16) -> Self {
        Self {
            name: name.into(),
            priority,
            mode: StorageMode::Managed,
            health: StorageHealth::Available,
            blobs: Mutex::default(),
            downloads: AtomicUsize::new(0),
        }
    }

    pub fn with(self, locator: &str, content: &[u8]) -> Self {
        let mut blobs = self.blobs.lock().unwrap();
        blobs.insert(locator.into(), content.into());
        drop(blobs);
        self
    }

    pub fn downloads(&self) -> usize {
        self.downloads.load(Ordering::SeqCst)
    }

    pub fn keys(&self) -> Vec<String> {
        self.blobs.lock().unwrap().keys().cloned().collect()
    }
}

impl FileBackend for FakeBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::S3
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> u16 {
        self.priority
    }

    fn mode(&self) -> StorageMode {
        self.mode
    }

    fn health(&self) -> BoxFuture<'_, StorageHealth> {
        Box::pin(async { self.health.clone() })
    }

    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, dsot_core::Result<bool>> {
        Box::pin(async move { Ok(self.blobs.lock().unwrap().contains_key(locator)) })
    }

    fn download_to_cache<'a>(
        &'a self,
        asset: &'a AudioAsset,
        locator: &'a str,
        cache: &'a BlobCache,
    ) -> BoxFuture<'a, dsot_core::Result<PathBuf>> {
        Box::pin(async move {
            self.downloads.fetch_add(1, Ordering::SeqCst);
            let content = self.blobs.lock().unwrap().get(locator).cloned();
            let content = content.ok_or_else(|| DsotError::Backend {
                name: self.name.clone(),
                message: "404".into(),
            })?;
            let (hash, size) = (&asset.blake3, asset.byte_size);
            cache.write_verified(hash, size, content.as_slice()).await
        })
    }

    fn upload_from_path<'a>(
        &'a self,
        asset: &'a AudioAsset,
        path: &'a Path,
    ) -> BoxFuture<'a, dsot_core::Result<String>> {
        Box::pin(async move {
            let content = std::fs::read(path).unwrap();
            let mut blobs = self.blobs.lock().unwrap();
            blobs.insert(asset.blake3.clone(), content);
            Ok(asset.blake3.clone())
        })
    }

    fn delete<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, dsot_core::Result<()>> {
        Box::pin(async move {
            self.blobs.lock().unwrap().remove(locator);
            Ok(())
        })
    }
}
