//! Copies everything in the library to storages that want a copy of it.
//!
//! A sweep fills one storage after the other, the latest files first. It asks
//! every source that turns out to be offline only once, and can be dropped at
//! any time: the next one continues with what is still missing.

mod missing;
mod source;
mod status;

use std::collections::HashSet;
use std::sync::Arc;

use n0_future::{BufferedStreamExt, StreamExt};

use super::{BandwidthLimiter, FileBackend, FileFetcher, LocalStorage, LocalVolumeBackend};
use super::{S3Backend, build_s3_backends, sync_to};
use crate::config::StorageConfig;
use crate::error::{DsotError, Result};
use crate::model::AudioAsset;
pub use missing::{missing_assets_for_volume, pending_mirror_count};
use source::{SweepSource, Trouble};
pub use status::{MirrorMonitor, MirrorReport, MirrorStatus};

/// Files looked up at once. In between, a sweep notices what was added since.
const BATCH: usize = 32;

/// A paired device to copy from.
#[derive(Debug, Clone)]
pub struct MirrorPeer {
    pub name: String,
    pub files: Arc<dyn FileBackend>,
}

/// The storages to fill: the given one, or all with `auto_mirror`.
pub fn mirror_targets(config: &StorageConfig, name: Option<&str>) -> Result<Vec<String>> {
    let Some(name) = name else {
        return Ok(config.auto_mirrored());
    };
    let local = config.local.get(name).map(|volume| volume.mode);
    let mode = local.or_else(|| config.s3.get(name).map(|backend| backend.mode));
    let mode = mode.ok_or_else(|| DsotError::BackendNotConfigured(name.to_string()))?;
    super::backend::require_managed(name, mode)?;
    Ok(vec![name.to_string()])
}

/// Copy what these storages lack, as far as it can be read right now. Problems
/// with single storages or files are reported without stopping the others.
pub async fn mirror_storages(
    storage: &LocalStorage,
    peers: Vec<MirrorPeer>,
    targets: &[String],
    monitor: &MirrorMonitor,
) -> Result<MirrorReport> {
    let running = monitor.start();
    let config = storage.config();
    let limiter = BandwidthLimiter::new(config.mirror_max_bytes_per_sec);
    let trouble = Trouble::new(monitor.clone());
    let peers = peers.into_iter();
    let mut sources: Vec<_> = peers
        .map(|peer| SweepSource::peer(peer, trouble.clone()))
        .collect();
    for backend in build_s3_backends(config)? {
        sources.push(SweepSource::cloud(backend, trouble.clone()));
    }
    let fetcher = FileFetcher::new(storage.clone(), sources).limited_by(limiter.clone());
    let sweep = Sweep {
        storage,
        fetcher,
        limiter,
        trouble,
        monitor,
    };
    for name in targets {
        monitor.enter(name);
        if let Err(error) = sweep.fill(name).await {
            log::warn!("cannot mirror to {name}: {error}");
            monitor.failed(name, &error);
        }
    }
    drop(running);
    Ok(monitor.report())
}

struct Sweep<'a> {
    storage: &'a LocalStorage,
    fetcher: FileFetcher,
    limiter: BandwidthLimiter,
    trouble: Trouble,
    monitor: &'a MirrorMonitor,
}

impl Sweep<'_> {
    fn target(&self, name: &str) -> Result<Box<dyn FileBackend>> {
        let Some(config) = self.storage.config().s3.get(name) else {
            let volume = LocalVolumeBackend::new(self.storage.clone(), name)?;
            return Ok(Box::new(volume));
        };
        let backend = S3Backend::new(name, config.clone())?;
        Ok(Box::new(backend.limited_by(self.limiter.clone())))
    }

    async fn fill(&self, name: &str) -> Result<()> {
        let target = self.target(name)?;
        sync_to::require_writable(&*target).await?;
        self.trouble.reset_failures();
        let parallel = self.storage.config().mirror_max_concurrent;
        let mut tried = HashSet::new();
        loop {
            let batch = self.next_batch(name, &mut tried).await?;
            if batch.is_empty() {
                return Ok(());
            }
            let mut copies = n0_future::stream::iter(batch)
                .map(|asset| self.copy(&*target, asset))
                .buffered_unordered(parallel);
            while copies.next().await.is_some() {
                if self.trouble.is_hopeless() {
                    let reason = "too many files could not be written".to_string();
                    let name = name.to_string();
                    return Err(DsotError::StorageUnavailable { name, reason });
                }
            }
        }
    }

    async fn next_batch(&self, name: &str, tried: &mut HashSet<String>) -> Result<Vec<AudioAsset>> {
        let (storage, name) = (self.storage.clone(), name.to_string());
        let known = std::mem::take(tried);
        let (batch, known) = self
            .storage
            .store()
            .with_async(move |store| {
                let library = store.library();
                let mut known = known;
                let mut batch = Vec::new();
                for (id, blake3) in missing_assets_for_volume(&library, &storage, &name)? {
                    if batch.len() == BATCH {
                        break;
                    }
                    if known.insert(blake3) {
                        batch.extend(library.get::<AudioAsset>(id)?);
                    }
                }
                Ok((batch, known))
            })
            .await?;
        *tried = known;
        Ok(batch)
    }

    async fn copy(&self, target: &dyn FileBackend, asset: AudioAsset) {
        let fetched = match self.fetcher.fetch(&asset).await {
            Ok(fetched) => fetched,
            Err(error) => {
                log::debug!("cannot mirror {} yet: {error}", asset.id);
                return self.monitor.skipped();
            }
        };
        if let Err(error) = sync_to::store(self.storage, target, &asset, &fetched.path).await {
            // The download is kept, so that it is not needed again next time.
            log::warn!("cannot mirror {} to {}: {error}", asset.id, target.name());
            self.trouble.cannot_write();
            return self.monitor.failed(&asset.id.to_string(), &error);
        }
        self.monitor.completed(asset.byte_size);
        // Only passed through; keeping it would use the space twice.
        if fetched.downloaded
            && let Err(error) = self.storage.cache().discard(&asset.blake3).await
        {
            log::warn!("cannot remove {} from the cache: {error}", asset.blake3);
        }
    }
}
