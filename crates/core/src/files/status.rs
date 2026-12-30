//! Every configured storage and whether it can be used.

use serde::Serialize;

use super::{FileBackend, LocalStorage, StorageHealth, build_s3_backends, pending_mirror_count};
use crate::config::{CACHE_VOLUME, NetworkConfig, PEERS_NAME, StorageMode};
use crate::error::{DsotError, Result};
use crate::model::{BackendKind, LocalFileSource};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StorageStatus {
    pub name: String,
    /// `local`, `s3`, `cache` or `peers`.
    pub kind: &'static str,
    pub priority: u16,
    pub mode: StorageMode,
    pub no_metadata: bool,
    /// Path of a volume, or name of a bucket.
    pub location: Option<String>,
    pub health: StorageHealth,
    /// Files known to be there; `None` for paired devices.
    pub file_count: Option<usize>,
    /// Whether it gets a copy of every file.
    pub auto_mirror: bool,
    /// Files it does not have yet, if it does.
    pub mirror_pending: Option<usize>,
}

/// All storages in the order they are tried.
pub async fn storage_status(
    storage: &LocalStorage,
    network: &NetworkConfig,
) -> Result<Vec<StorageStatus>> {
    let local = storage.clone();
    let mut rows = super::volume::blocking(move || local_rows(&local)).await?;
    rows.push(peers_row(network));
    // Unreachable servers take a while, so ask all of them at once.
    let checks: Vec<_> = build_s3_backends(storage.config())?
        .into_iter()
        .map(|backend| {
            let name = backend.name().to_string();
            (name, tokio::spawn(async move { backend.health().await }))
        })
        .collect();
    for (name, check) in checks {
        let health = check.await;
        let health = health.map_err(|error| DsotError::Aborted(error.to_string()))?;
        rows.push(bucket_row(storage, name, health)?);
    }
    rows.sort_by_key(|row| row.priority);
    Ok(rows)
}

fn bucket_row(
    storage: &LocalStorage,
    name: String,
    health: StorageHealth,
) -> Result<StorageStatus> {
    let config = storage.config().s3.get(&name);
    let config = config.ok_or_else(|| DsotError::BackendNotConfigured(name.clone()))?;
    let files = storage
        .store()
        .with(|store| store.library().locations_in(&BackendKind::S3, &name))?;
    Ok(StorageStatus {
        kind: "s3",
        priority: config.priority,
        mode: config.mode,
        no_metadata: config.no_metadata,
        location: Some(config.bucket.clone()),
        health,
        file_count: Some(files.len()),
        auto_mirror: config.auto_mirror,
        mirror_pending: pending(storage, &name, config.auto_mirror)?,
        name,
    })
}

fn pending(storage: &LocalStorage, name: &str, auto_mirror: bool) -> Result<Option<usize>> {
    let count = || {
        let store = storage.store();
        store.with(|store| pending_mirror_count(&store.library(), storage, name))
    };
    auto_mirror.then(count).transpose()
}

fn local_rows(storage: &LocalStorage) -> Result<Vec<StorageStatus>> {
    let config = storage.config();
    let mut rows = Vec::new();
    for (name, volume) in &config.local {
        let files = storage
            .store()
            .with(|store| store.library().local_files_in_volume(name))?;
        rows.push(StorageStatus {
            name: name.clone(),
            kind: "local",
            priority: volume.priority,
            mode: volume.mode,
            no_metadata: volume.no_metadata,
            location: Some(volume.path.display().to_string()),
            health: storage.volume_health(name)?,
            file_count: Some(files.len()),
            auto_mirror: volume.auto_mirror,
            mirror_pending: pending(storage, name, volume.auto_mirror)?,
        });
    }
    let cached = storage.store().with(|store| {
        let library = store.library();
        library.local_files_by_source(LocalFileSource::Cache)
    })?;
    rows.push(StorageStatus {
        name: CACHE_VOLUME.to_string(),
        kind: "cache",
        priority: config.cache_priority,
        mode: StorageMode::Managed,
        no_metadata: true,
        location: None,
        health: StorageHealth::Available,
        file_count: Some(cached.len()),
        auto_mirror: false,
        mirror_pending: None,
    });
    Ok(rows)
}

fn peers_row(network: &NetworkConfig) -> StorageStatus {
    StorageStatus {
        name: PEERS_NAME.to_string(),
        kind: "peers",
        priority: network.peer_priority,
        mode: StorageMode::ReadOnly,
        no_metadata: true,
        location: None,
        health: if network.enabled {
            StorageHealth::Available
        } else {
            StorageHealth::unavailable("networking is disabled")
        },
        file_count: None,
        auto_mirror: false,
        mirror_pending: None,
    }
}
