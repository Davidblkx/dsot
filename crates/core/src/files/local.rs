//! The files on this device: local volumes and the download cache.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::cache::BlobCache;
use super::health::{StorageHealth, check_volume};
use super::marker::ensure_marker;
use crate::config::{
    CACHE_VOLUME, DEFAULT_VOLUME, DsotConfig, LocalVolumeConfig, StorageConfig, StorageMode,
    default_volume_path,
};
use crate::error::{DsotError, Result};
use crate::model::{BackendKind, LocalFile, LocalFileSource};
use crate::storage::{LibraryService, SharedStore};

/// Cloneable access to everything stored on this device.
#[derive(Debug, Clone)]
pub struct LocalStorage(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    store: SharedStore,
    endpoint_id: String,
    data_dir: PathBuf,
    config: StorageConfig,
}

/// A copy of an asset that was just seen on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalCopy {
    pub path: PathBuf,
    pub file: LocalFile,
}

impl LocalStorage {
    /// `endpoint_id` identifies this device in synced file locations.
    pub fn new(store: SharedStore, endpoint_id: impl ToString, config: &DsotConfig) -> Self {
        Self(Arc::new(Inner {
            store,
            endpoint_id: endpoint_id.to_string(),
            data_dir: config.data_dir.clone(),
            config: config.storage.clone(),
        }))
    }

    pub fn store(&self) -> &SharedStore {
        &self.0.store
    }

    pub fn endpoint_id(&self) -> &str {
        &self.0.endpoint_id
    }

    pub fn config(&self) -> &StorageConfig {
        &self.0.config
    }

    pub fn cache(&self) -> BlobCache {
        BlobCache::new(self.clone(), self.0.data_dir.join("blobs"))
    }

    pub fn volume(&self, name: &str) -> Result<&LocalVolumeConfig> {
        let volume = self.config().local.get(name);
        volume.ok_or_else(|| DsotError::BackendNotConfigured(name.to_string()))
    }

    pub fn volume_health(&self, name: &str) -> Result<StorageHealth> {
        let volume = self.volume(name)?;
        let state = self
            .store()
            .with(|store| check_volume(&store.library(), name, volume))?;
        Ok(state.into())
    }

    /// Create the built-in music folder the first time it is needed. A volume
    /// that was used before, or that the user placed elsewhere, is never
    /// created: it may just not be mounted.
    pub fn prepare_default_volume(&self) -> Result<()> {
        let Some(volume) = self.config().local.get(DEFAULT_VOLUME) else {
            return Ok(());
        };
        let built_in = volume.path == default_volume_path(&self.0.data_dir);
        if !built_in || volume.mode != StorageMode::Managed || volume.path.exists() {
            return Ok(());
        }
        self.store().with(|store| {
            let mut library = store.library();
            if library.volume_id(DEFAULT_VOLUME)?.is_some() {
                return Ok(());
            }
            fs::create_dir_all(&volume.path).map_err(DsotError::io(&volume.path))?;
            ensure_marker(&mut library, DEFAULT_VOLUME, &volume.path)
        })
    }

    /// Copies indexed on this device with their read priority, best first.
    /// They may be gone, see [`Self::open`].
    pub(super) fn candidates(
        &self,
        library: &LibraryService<'_>,
        blake3: &str,
    ) -> Result<Vec<(u16, LocalFile)>> {
        let config = self.config();
        let mut found: Vec<_> = library
            .local_files_by_blake3(blake3)?
            .into_iter()
            .filter_map(|file| match file.source {
                LocalFileSource::Cache => Some((config.cache_priority, file)),
                LocalFileSource::Volume => {
                    Some((config.local.get(&file.volume_name)?.priority, file))
                }
            })
            .collect();
        found.sort_by(|(a, x), (b, y)| {
            (a, x.source.as_str() == "cache", &x.volume_name).cmp(&(
                b,
                y.source.as_str() == "cache",
                &y.volume_name,
            ))
        });
        Ok(found)
    }

    /// Check that an indexed file is still there, on a healthy volume.
    pub(super) fn open(
        &self,
        library: &LibraryService<'_>,
        file: LocalFile,
    ) -> Result<Option<LocalCopy>> {
        let root = if file.volume_name == CACHE_VOLUME {
            self.cache().root().to_path_buf()
        } else {
            let volume = self.volume(&file.volume_name)?;
            let state = check_volume(library, &file.volume_name, volume)?;
            if !StorageHealth::from(state).is_available() {
                return Ok(None);
            }
            volume.path.clone()
        };
        let path = join_rel(&root, &file.rel_path);
        let unchanged = fs::metadata(&path)
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.byte_size);
        Ok(unchanged.then_some(LocalCopy { path, file }))
    }

    /// Every available local copy, best first.
    pub async fn copies(&self, blake3: &str) -> Result<Vec<LocalCopy>> {
        let (storage, blake3) = (self.clone(), blake3.to_string());
        self.store()
            .with_async(move |store| {
                let library = store.library();
                let mut copies = Vec::new();
                for (_, file) in storage.candidates(&library, &blake3)? {
                    copies.extend(storage.open(&library, file)?);
                }
                Ok(copies)
            })
            .await
    }

    /// The best available local copy, marking it as used.
    pub async fn resolve(&self, blake3: &str) -> Result<Option<LocalCopy>> {
        let (storage, blake3) = (self.clone(), blake3.to_string());
        self.store()
            .with_async(move |store| {
                let mut library = store.library();
                for (_, file) in storage.candidates(&library, &blake3)? {
                    if let Some(copy) = storage.open(&library, file)? {
                        let (file, now) = (&copy.file, library.now_ms());
                        library.touch_local_file(&file.volume_name, &file.rel_path, now)?;
                        return Ok(Some(copy));
                    }
                }
                Ok(None)
            })
            .await
    }

    /// Bring the synced `Peer` location of this device in line with the copies
    /// it holds. Writes nothing when it already is.
    pub(super) fn update_advertisement(
        &self,
        library: &mut LibraryService<'_>,
        blake3: &str,
    ) -> Result<()> {
        let own = self.endpoint_id();
        let offered = |file: &LocalFile| match file.source {
            LocalFileSource::Cache => true,
            LocalFileSource::Volume => {
                let volume = self.config().local.get(&file.volume_name);
                volume.is_some_and(|volume| volume.advertise_to_peers)
            }
        };
        let offered = library.local_files_by_blake3(blake3)?.iter().any(offered);
        let known = library.locations_by_blake3(blake3)?;
        let known = known
            .iter()
            .any(|l| l.backend_kind == BackendKind::Peer && l.backend_ref == own);
        if offered && !known {
            if let Some(asset) = library.find_asset_by_blake3(blake3)? {
                library.register_location(asset.id, BackendKind::Peer, own, blake3)?;
            }
        } else if known && !offered {
            for asset in library.assets_by_blake3(blake3)? {
                library.remove_location(asset.id, &BackendKind::Peer, own)?;
            }
        }
        Ok(())
    }
}

/// Resolve a stored relative path with the separators of this platform.
pub(super) fn join_rel(root: &Path, rel_path: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    path.extend(rel_path.split('/'));
    path
}

/// Modification time in milliseconds, also for dates before 1970.
pub(super) fn mtime_ms(metadata: &fs::Metadata) -> i64 {
    let Ok(modified) = metadata.modified() else {
        return 0;
    };
    let millis = |duration: std::time::Duration| i64::try_from(duration.as_millis());
    match modified.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => millis(after).unwrap_or(i64::MAX),
        Err(before) => millis(before.duration()).map_or(i64::MIN, |ms| -ms),
    }
}
