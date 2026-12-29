//! Reading from and writing to `[storage.local.<name>]` volumes.

use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::backend::{BoxFuture, FileBackend, LOCAL_KIND, require_managed};
use super::health::{StorageHealth, check_volume};
use super::layout::{self, LayoutFields};
use super::local::{LocalStorage, join_rel, mtime_ms};
use super::marker::ensure_marker;
use super::{BlobCache, hash};
use crate::config::{LocalVolumeConfig, StorageMode};
use crate::error::{DsotError, Result};
use crate::model::{Artist, AudioAsset, BackendKind, LocalFile, LocalFileSource, Recording};
use crate::storage::LibraryService;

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
                    let fields = layout_fields(&library, &asset)?;
                    layout::render(&backend.config.layout, &fields).map_err(|message| {
                        DsotError::Backend {
                            name: backend.name.clone(),
                            message,
                        }
                    })
                }
            })
            .await?;
        // Copying can take long, so it happens without holding the store.
        let root = self.config.path.clone();
        let blake3 = asset.blake3.clone();
        let placed = blocking(move || place(&root, &preferred, &blake3, &source)).await?;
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
        let mut folder = path.parent();
        while let Some(empty) = folder.filter(|folder| *folder != self.config.path) {
            if fs::remove_dir(empty).is_err() {
                break; // not empty
            }
            folder = empty.parent();
        }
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

/// What the catalog knows about an asset, for naming its file.
fn layout_fields(library: &LibraryService<'_>, asset: &AudioAsset) -> Result<LayoutFields> {
    let mut fields = LayoutFields {
        disc: 1,
        ext: asset.codec.file_extension().to_string(),
        ..Default::default()
    };
    let recording = asset.recording_id.map(|id| library.get::<Recording>(id));
    let Some(recording) = recording.transpose()?.flatten() else {
        return Ok(fields);
    };
    if let Some((track, group)) = library.placement_of(&recording)? {
        let artist = library.get::<Artist>(group.artist_id)?;
        fields.artist = artist.map(|artist| artist.name);
        fields.album = Some(group.title);
        fields.disc = track.disc_number;
        fields.track = track.position;
        fields.title = Some(track.title);
    } else {
        fields.title = Some(recording.title);
    }
    Ok(fields)
}

/// Copy `source` into the volume and return its relative path. Existing files
/// are never overwritten: the same content is reused, and other content makes
/// the new file use a name with part of its hash.
fn place(root: &Path, preferred: &str, blake3: &str, source: &Path) -> Result<String> {
    let short = blake3.get(..8).unwrap_or(blake3);
    let alternative = match preferred.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem} [{short}].{ext}"),
        None => format!("{preferred} [{short}]"),
    };
    for rel_path in [preferred, &alternative] {
        let target = join_rel(root, rel_path);
        if !target.try_exists().map_err(DsotError::io(&target))? {
            copy_verified(root, &target, blake3, source)?;
            return Ok(rel_path.to_string());
        }
        if target.is_file() && hash::hash_file(&target)? == blake3 {
            return Ok(rel_path.to_string());
        }
    }
    Err(DsotError::Io {
        path: join_rel(root, &alternative),
        source: std::io::ErrorKind::AlreadyExists.into(),
    })
}

fn copy_verified(root: &Path, target: &Path, blake3: &str, source: &Path) -> Result<()> {
    let temp = root.join(format!(".dsot-{}.tmp", Uuid::new_v4()));
    let copy = || {
        let mut file = fs::File::create_new(&temp).map_err(DsotError::io(&temp))?;
        hash::expect(blake3, hash::copy_hashing(source, &mut file)?)?;
        file.sync_all().map_err(DsotError::io(&temp))?;
        drop(file);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder).map_err(DsotError::io(folder))?;
        }
        fs::rename(&temp, target).map_err(DsotError::io(target))
    };
    let result = copy();
    if result.is_err() {
        let _ = fs::remove_file(&temp); // may not exist
    }
    result
}
