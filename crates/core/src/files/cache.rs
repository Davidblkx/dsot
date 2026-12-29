//! Content-addressed cache of downloaded files.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use super::hash;
use super::local::{LocalStorage, join_rel, mtime_ms};
use crate::config::CACHE_VOLUME;
use crate::error::{DsotError, Result};
use crate::model::{LocalFile, LocalFileSource};
use crate::storage::LibraryService;

/// Partial downloads older than this were left behind by a crash.
const STALE_TEMP_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// `<data_dir>/blobs/<aa>/<blake3>`
#[derive(Debug, Clone)]
pub struct BlobCache {
    storage: LocalStorage,
    root: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CacheStatus {
    pub files: usize,
    pub bytes: u64,
    pub pinned_files: usize,
    pub pinned_bytes: u64,
    /// Size `prune` reduces the cache to by default.
    pub max_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PruneReport {
    pub evicted: usize,
    pub freed_bytes: u64,
    pub remaining_bytes: u64,
    pub errors: Vec<String>,
}

impl BlobCache {
    pub(super) const fn new(storage: LocalStorage, root: PathBuf) -> Self {
        Self { storage, root }
    }

    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// Where the content with this hash is stored once downloaded.
    pub fn blob_path(&self, blake3: &str) -> Result<PathBuf> {
        hash::check(blake3)?;
        Ok(join_rel(&self.root, &rel_path(blake3)))
    }

    /// Path of a complete download.
    pub fn resolve_cached_path(&self, blake3: &str) -> Result<Option<PathBuf>> {
        let path = self.blob_path(blake3)?;
        Ok(path.is_file().then_some(path))
    }

    /// Start a download of `byte_size` bytes.
    pub async fn writer(&self, blake3: &str, byte_size: u64) -> Result<BlobWriter> {
        let target = self.blob_path(blake3)?;
        let folder = self.root.join(".tmp");
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(DsotError::io(&folder))?;
        let temp = TempFile(folder.join(Uuid::new_v4().to_string()));
        let file = tokio::fs::File::create_new(&temp.0)
            .await
            .map_err(DsotError::io(&temp.0))?;
        Ok(BlobWriter {
            cache: self.clone(),
            blake3: blake3.to_string(),
            byte_size,
            target,
            temp,
            file,
            hasher: blake3::Hasher::new(),
            written: 0,
        })
    }

    /// Store everything `reader` yields if it matches the hash.
    pub async fn write_verified(
        &self,
        blake3: &str,
        byte_size: u64,
        mut reader: impl AsyncRead + Unpin,
    ) -> Result<PathBuf> {
        let mut writer = self.writer(blake3, byte_size).await?;
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let read = reader
                .read(&mut buffer)
                .await
                .map_err(DsotError::io(&writer.target))?;
            if read == 0 {
                return writer.finish().await;
            }
            writer.write(&buffer[..read]).await?;
        }
    }

    pub fn status(&self) -> Result<CacheStatus> {
        self.storage.store().with(|store| {
            let library = store.library();
            let mut status = CacheStatus {
                files: 0,
                bytes: 0,
                pinned_files: 0,
                pinned_bytes: 0,
                max_bytes: self.storage.config().cache_max_bytes,
            };
            for file in library.local_files_by_source(LocalFileSource::Cache)? {
                status.files += 1;
                status.bytes += file.byte_size;
                if library.is_content_pinned(&file.blake3)? {
                    status.pinned_files += 1;
                    status.pinned_bytes += file.byte_size;
                }
            }
            Ok(status)
        })
    }

    /// Remove the least recently used downloads until at most `max_bytes`
    /// remain. Pinned assets and files in volumes are never touched.
    pub fn prune(&self, max_bytes: u64) -> Result<PruneReport> {
        self.remove_stale_downloads();
        self.storage.store().with(|store| {
            let mut library = store.library();
            let files = library.local_files_by_source(LocalFileSource::Cache)?;
            let mut report = PruneReport {
                remaining_bytes: files.iter().map(|file| file.byte_size).sum(),
                ..Default::default()
            };
            for file in &files {
                if report.remaining_bytes <= max_bytes {
                    break;
                }
                if library.is_content_pinned(&file.blake3)? {
                    continue;
                }
                match self.evict(&mut library, file) {
                    Ok(()) => {
                        report.evicted += 1;
                        report.freed_bytes += file.byte_size;
                        report.remaining_bytes -= file.byte_size;
                    }
                    Err(error) => report.errors.push(error.to_string()),
                }
            }
            Ok(report)
        })
    }

    fn evict(&self, library: &mut LibraryService<'_>, file: &LocalFile) -> Result<()> {
        let path = self.blob_path(&file.blake3)?;
        match fs::remove_file(&path) {
            Err(source) if source.kind() != ErrorKind::NotFound => {
                return Err(DsotError::Io { path, source });
            }
            _ => {}
        }
        library.remove_local_file(CACHE_VOLUME, &file.rel_path)?;
        self.storage.update_advertisement(library, &file.blake3)
    }

    fn remove_stale_downloads(&self) {
        let Ok(entries) = fs::read_dir(self.root.join(".tmp")) else {
            return;
        };
        for entry in entries.flatten() {
            let modified = entry.metadata().and_then(|metadata| metadata.modified());
            let stale =
                modified.is_ok_and(|time| time.elapsed().is_ok_and(|age| age > STALE_TEMP_AGE));
            if stale && let Err(error) = fs::remove_file(entry.path()) {
                log::warn!("cannot remove {}: {error}", entry.path().display());
            }
        }
    }

    async fn record(&self, blake3: &str, path: &Path) -> Result<()> {
        let metadata = tokio::fs::metadata(path)
            .await
            .map_err(DsotError::io(path))?;
        let storage = self.storage.clone();
        let blake3 = blake3.to_string();
        self.storage
            .store()
            .with_async(move |store| {
                let mut library = store.library();
                let file = LocalFile {
                    volume_name: CACHE_VOLUME.to_string(),
                    rel_path: rel_path(&blake3),
                    source: LocalFileSource::Cache,
                    mtime_ms: mtime_ms(&metadata),
                    byte_size: metadata.len(),
                    last_accessed_ms: library.now_ms(),
                    blake3,
                };
                library.upsert_local_file(&file)?;
                storage.update_advertisement(&mut library, &file.blake3)
            })
            .await
    }
}

fn rel_path(blake3: &str) -> String {
    format!("{}/{blake3}", &blake3[..2])
}

/// Removed when dropped, unless it was moved to its final place.
#[derive(Debug)]
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// An unfinished download. Dropping it discards the data.
#[derive(Debug)]
pub struct BlobWriter {
    cache: BlobCache,
    blake3: String,
    byte_size: u64,
    target: PathBuf,
    file: tokio::fs::File,
    temp: TempFile,
    hasher: blake3::Hasher,
    written: u64,
}

impl BlobWriter {
    pub async fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.written += bytes.len() as u64;
        if self.written > self.byte_size {
            // Do not let a faulty source fill the disk.
            return Err(DsotError::HashMismatch {
                expected: self.blake3.clone(),
                actual: format!("more than the expected {} bytes", self.byte_size),
            });
        }
        self.hasher.update(bytes);
        self.file
            .write_all(bytes)
            .await
            .map_err(DsotError::io(&self.temp.0))
    }

    /// Verify the content and add it to the cache.
    pub async fn finish(mut self) -> Result<PathBuf> {
        hash::expect(&self.blake3, self.hasher.finalize().to_hex().to_string())?;
        self.file
            .flush()
            .await
            .map_err(DsotError::io(&self.temp.0))?;
        self.file
            .sync_all()
            .await
            .map_err(DsotError::io(&self.temp.0))?;
        if let Some(folder) = self.target.parent() {
            tokio::fs::create_dir_all(folder)
                .await
                .map_err(DsotError::io(folder))?;
        }
        tokio::fs::rename(&self.temp.0, &self.target)
            .await
            .map_err(DsotError::io(&self.target))?;
        self.cache.record(&self.blake3, &self.target).await?;
        Ok(self.target.clone())
    }
}
