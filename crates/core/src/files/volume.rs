//! Reading from and writing to `[storage.local.<name>]` volumes.

use std::fs;
use std::path::{Path, PathBuf};

use super::BlobCache;
use super::backend::{BoxFuture, FileBackend, LOCAL_KIND, require_managed};
use super::health::{StorageHealth, check_volume};
use super::local::{LocalStorage, join_rel, mtime_ms};
use super::marker::ensure_marker;
use super::naming;
use super::placing::{Slot, Staged, find_slot, prune_empty_folders};
use crate::config::{LocalVolumeConfig, StorageMode};
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, BackendKind, LocalFile, LocalFileSource};

/// A local volume as a target for copies.
#[derive(Debug, Clone)]
pub struct LocalVolumeBackend {
    storage: LocalStorage,
    name: String,
    config: LocalVolumeConfig,
}

impl LocalVolumeBackend {
    pub fn new(storage: LocalStorage, name: &str) -> Result<Self> {
        let config = storage.volume(name)?.clone();
        Ok(Self {
            storage,
            name: name.to_string(),
            config,
        })
    }

    async fn upload(&self, asset: &AudioAsset, source: &Path) -> Result<String> {
        require_managed(&self.name, self.config.mode)?;
        let (backend, asset, source) = (self.clone(), asset.clone(), source.to_path_buf());
        let preferred = self
            .storage
            .store()
            .with_async({
                let (backend, asset) = (backend.clone(), asset.clone());
                move |store| {
                    let mut library = store.library();
                    let state = check_volume(&library, &backend.name, &backend.config)?;
                    StorageHealth::from(state).require(&backend.name)?;
                    ensure_marker(&mut library, &backend.name, &backend.config.path)?;
                    let fields = naming::fields_of(&library, &asset)?;
                    naming::render(&backend.name, &backend.config, &fields)
                }
            })
            .await?;
        // Copying can take long, so it happens without holding the store.
        let root = self.config.path.clone();
        let blake3 = asset.blake3.clone();
        let placed = blocking(move || {
            Ok(match find_slot(&root, &preferred, &blake3)? {
                Slot::Same(rel_path) => rel_path,
                Slot::Free(rel_path) => {
                    Staged::copy(&root, &source, &blake3)?.place(&rel_path)?;
                    rel_path
                }
            })
        })
        .await?;
        self.storage
            .store()
            .with_async(move |store| {
                let mut library = store.library();
                let path = join_rel(&backend.config.path, &placed);
                let metadata = fs::metadata(&path).map_err(DsotError::io(&path))?;
                library.upsert_local_file(&LocalFile {
                    volume_name: backend.name.clone(),
                    rel_path: placed.clone(),
                    blake3: asset.blake3.clone(),
                    source: LocalFileSource::Volume,
                    mtime_ms: mtime_ms(&metadata),
                    byte_size: metadata.len(),
                    last_accessed_ms: library.now_ms(),
                })?;
                let storage = &backend.storage;
                storage.update_advertisement(&mut library, &asset.blake3)?;
                Ok(placed)
            })
            .await
    }

    async fn remove(&self, rel_path: &str) -> Result<()> {
        require_managed(&self.name, self.config.mode)?;
        let (backend, rel_path) = (self.clone(), rel_path.to_string());
        self.storage
            .store()
            .with_async(move |store| {
                let mut library = store.library();
                let state = check_volume(&library, &backend.name, &backend.config)?;
                StorageHealth::from(state).require(&backend.name)?;
                let Some(file) = library.local_file(&backend.name, &rel_path)? else {
                    return Ok(());
                };
                backend.remove_unchanged(&file)?;
                library.remove_local_file(&backend.name, &rel_path)?;
                let storage = &backend.storage;
                storage.update_advertisement(&mut library, &file.blake3)
            })
            .await
    }

    /// Delete a file, unless it was replaced by something not indexed yet.
    fn remove_unchanged(&self, file: &LocalFile) -> Result<()> {
        let path = join_rel(&self.config.path, &file.rel_path);
        let Ok(metadata) = fs::metadata(&path) else {
            return Ok(()); // already gone
        };
        if metadata.len() != file.byte_size || mtime_ms(&metadata) != file.mtime_ms {
            return Err(DsotError::Backend {
                name: self.name.clone(),
                message: format!(
                    "{} changed since the last scan; scan the volume first",
                    file.rel_path
                ),
            });
        }
        fs::remove_file(&path).map_err(DsotError::io(&path))?;
        prune_empty_folders(&self.config.path, &path);
        Ok(())
    }
}

impl FileBackend for LocalVolumeBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Custom(LOCAL_KIND.to_string())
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
        let health = self.storage.volume_health(&self.name);
        let health = health.unwrap_or_else(|error| StorageHealth::unavailable(error.to_string()));
        Box::pin(std::future::ready(health))
    }

    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<bool>> {
        let path = join_rel(&self.config.path, locator);
        Box::pin(async move { Ok(path.is_file()) })
    }

    fn download_to_cache<'a>(
        &'a self,
        asset: &'a AudioAsset,
        locator: &'a str,
        cache: &'a BlobCache,
    ) -> BoxFuture<'a, Result<PathBuf>> {
        Box::pin(async move {
            let path = join_rel(&self.config.path, locator);
            let file = tokio::fs::File::open(&path)
                .await
                .map_err(DsotError::io(&path))?;
            cache
                .write_verified(&asset.blake3, asset.byte_size, file)
                .await
        })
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

pub(super) async fn blocking<T: Send + 'static>(
    action: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(action)
        .await
        .map_err(|error| DsotError::Backend {
            name: LOCAL_KIND.to_string(),
            message: error.to_string(),
        })?
}
