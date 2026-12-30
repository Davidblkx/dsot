//! Finds the best available copy of an asset.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use super::{BandwidthLimiter, FileBackend, LocalStorage, StorageHealth};
use crate::config::CACHE_VOLUME;
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, LocalFile, LocalFileSource};

/// How long a health check stays valid, so fetching many assets does not wait
/// for the same offline device every time.
const HEALTH_TTL: Duration = Duration::from_secs(30);

/// A local file with the content of an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub path: PathBuf,
    /// Name of the storage it came from.
    pub source: String,
    /// `false` if this device already had a copy.
    pub downloaded: bool,
}

enum Candidate {
    Local(LocalFile),
    Remote(Arc<dyn FileBackend>, String),
}

/// Tries local volumes, the cache and remote backends by ascending priority,
/// skipping those that are unavailable.
#[derive(Debug)]
pub struct FileFetcher {
    storage: LocalStorage,
    backends: Vec<Arc<dyn FileBackend>>,
    limiter: BandwidthLimiter,
    health: Mutex<HashMap<String, (Instant, StorageHealth)>>,
}

impl FileFetcher {
    pub fn new(storage: LocalStorage, backends: Vec<Arc<dyn FileBackend>>) -> Self {
        Self {
            storage,
            backends,
            limiter: BandwidthLimiter::default(),
            health: Mutex::default(),
        }
    }

    /// Slow down all downloads together.
    pub fn limited_by(self, limiter: BandwidthLimiter) -> Self {
        Self { limiter, ..self }
    }

    pub const fn storage(&self) -> &LocalStorage {
        &self.storage
    }

    /// Return a local copy, downloading into the cache if necessary.
    pub async fn fetch(&self, asset: &AudioAsset) -> Result<Fetched> {
        let mut problems = Vec::new();
        let mut failure = None;
        for candidate in self.candidates(asset).await? {
            match candidate {
                Candidate::Local(file) => match self.open_local(file).await? {
                    Ok(fetched) => return Ok(fetched),
                    Err(problem) => problems.push(problem),
                },
                Candidate::Remote(backend, locator) => {
                    let name = backend.name();
                    if let StorageHealth::Unavailable { reason } = self.health(&*backend).await {
                        problems.push(format!("{name}: {reason}"));
                        continue;
                    }
                    let cache = self.storage.cache().limited_by(self.limiter.clone());
                    match backend.download_to_cache(asset, &locator, &cache).await {
                        Ok(path) => {
                            return Ok(Fetched {
                                path,
                                source: name.to_string(),
                                downloaded: true,
                            });
                        }
                        Err(error) => {
                            log::warn!("cannot fetch {} from {name}: {error}", asset.blake3);
                            problems.push(format!("{name}: {error}"));
                            failure.get_or_insert(error);
                        }
                    }
                }
            }
        }
        match failure {
            // Keep the specific error when there is nothing else to report.
            Some(error) if problems.len() == 1 => Err(error),
            _ => Err(DsotError::BlobNotAvailable {
                blake3: asset.blake3.clone(),
                reason: if problems.is_empty() {
                    "no usable storage is known to have it".to_string()
                } else {
                    problems.join("; ")
                },
            }),
        }
    }

    async fn candidates(&self, asset: &AudioAsset) -> Result<Vec<Candidate>> {
        let (storage, blake3) = (self.storage.clone(), asset.blake3.clone());
        let (local, locations) = self
            .storage
            .store()
            .with_async(move |store| {
                let library = store.library();
                Ok((
                    storage.candidates(&library, &blake3)?,
                    library.locations_by_blake3(&blake3)?,
                ))
            })
            .await?;
        let mut candidates: Vec<_> = local
            .into_iter()
            .map(|(priority, file)| (priority, Candidate::Local(file)))
            .collect();
        for backend in &self.backends {
            let kind = backend.kind();
            for location in &locations {
                if location.backend_kind == kind && location.backend_ref == backend.name() {
                    let remote = Candidate::Remote(backend.clone(), location.locator.clone());
                    candidates.push((backend.priority(), remote));
                }
            }
        }
        candidates.sort_by_key(|(priority, _)| *priority); // stable: local first
        Ok(candidates.into_iter().map(|(_, c)| c).collect())
    }

    async fn open_local(&self, file: LocalFile) -> Result<std::result::Result<Fetched, String>> {
        let storage = self.storage.clone();
        self.storage
            .store()
            .with_async(move |store| {
                let mut library = store.library();
                let is_cache = file.source == LocalFileSource::Cache;
                let source = if is_cache {
                    CACHE_VOLUME.to_string()
                } else {
                    file.volume_name.clone()
                };
                let Some(copy) = storage.open(&library, file)? else {
                    return Ok(Err(format!(
                        "{source}: the file or its volume is unavailable"
                    )));
                };
                let now = library.now_ms();
                library.touch_local_file(&source, &copy.file.rel_path, now)?;
                Ok(Ok(Fetched {
                    path: copy.path,
                    source,
                    downloaded: false,
                }))
            })
            .await
    }

    async fn health(&self, backend: &dyn FileBackend) -> StorageHealth {
        let mut known = self.health.lock().await;
        if let Some((checked, health)) = known.get(backend.name())
            && checked.elapsed() < HEALTH_TTL
        {
            return health.clone();
        }
        let health = backend.health().await;
        let entry = (Instant::now(), health.clone());
        known.insert(backend.name().to_string(), entry);
        health
    }
}
