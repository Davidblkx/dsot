use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::config::{CACHE_VOLUME, PEERS_NAME, StorageMode};
use dsot_core::files::{
    FileBackend, LocalStorage, StorageHealth, build_s3_backends, remap_local_volume,
};
use serde::Serialize;
use serde_json::json;

use super::print_list;
use crate::context::{ConfigSources, Context};

#[derive(Debug, Subcommand)]
pub enum StorageCommand {
    /// List every storage in the order it is tried, and whether it is usable.
    Status,
    /// Point a local volume to its new location, keeping its indexed files.
    Remap { volume: String, new_path: PathBuf },
}

pub async fn run(
    command: StorageCommand,
    sources: &ConfigSources,
    context: &Context,
) -> Result<()> {
    match command {
        StorageCommand::Status => status(context).await,
        StorageCommand::Remap { volume, new_path } => remap(&volume, &new_path, sources, context),
    }
}

#[derive(Debug, Serialize)]
struct Row {
    name: String,
    kind: &'static str,
    priority: u16,
    mode: StorageMode,
    location: Option<String>,
    health: StorageHealth,
}

async fn status(context: &Context) -> Result<()> {
    let session = context.open_files()?;
    let mut rows = local_rows(context, &session.storage)?;
    // Unreachable servers take a while, so ask all of them at once.
    let checks: Vec<_> = build_s3_backends(session.storage.config())?
        .into_iter()
        .map(|backend| {
            let name = backend.name().to_string();
            (name, tokio::spawn(async move { backend.health().await }))
        })
        .collect();
    for (name, check) in checks {
        let config = &session.storage.config().s3[&name];
        rows.push(Row {
            kind: "s3",
            priority: config.priority,
            mode: config.mode,
            location: Some(config.bucket.clone()),
            health: check.await?,
            name,
        });
    }
    session.close().await?;
    rows.sort_by_key(|row| row.priority);
    print_list(context, &rows, |row| {
        let health = match &row.health {
            StorageHealth::Available => "available".to_string(),
            StorageHealth::Unavailable { reason } => format!("unavailable ({reason})"),
        };
        let location = row.location.as_ref();
        let location = location.map_or_else(String::new, |place| format!("  {place}"));
        format!(
            "{:>3}  {}  {}, {}{location}  {health}",
            row.priority, row.name, row.kind, row.mode
        )
    })
}

/// Storages that can be checked without a network.
fn local_rows(context: &Context, storage: &LocalStorage) -> Result<Vec<Row>> {
    let config = storage.config();
    let mut rows = Vec::new();
    for (name, volume) in &config.local {
        rows.push(Row {
            name: name.clone(),
            kind: "local",
            priority: volume.priority,
            mode: volume.mode,
            location: Some(volume.path.display().to_string()),
            health: storage.volume_health(name)?,
        });
    }
    rows.push(Row {
        name: CACHE_VOLUME.to_string(),
        kind: "cache",
        priority: config.cache_priority,
        mode: StorageMode::Managed,
        location: None,
        health: StorageHealth::Available,
    });
    let network = &context.config.network;
    rows.push(Row {
        name: PEERS_NAME.to_string(),
        kind: "peers",
        priority: network.peer_priority,
        mode: StorageMode::ReadOnly,
        location: None,
        health: if network.enabled {
            StorageHealth::Available
        } else {
            StorageHealth::unavailable("networking is disabled")
        },
    });
    Ok(rows)
}

fn remap(volume: &str, path: &Path, sources: &ConfigSources, context: &Context) -> Result<()> {
    let config_path = sources.target_path()?;
    if !config_path.exists() {
        bail!(
            "{} does not exist; create it with `dsot config init`",
            config_path.display()
        );
    }
    let (identity, mut store) = context.open_device()?;
    let known_id = store.library().volume_id(volume)?;
    remap_local_volume(&config_path, volume, path, known_id)?;

    let config = sources.load()?.config;
    let store = dsot_core::storage::SharedStore::new(store);
    let storage = LocalStorage::new(store, identity.endpoint_id(), &config);
    let path = &storage.volume(volume)?.path;
    let health = storage.volume_health(volume)?;
    let report = json!({ "volume": volume, "path": path, "health": health });
    context.output.emit(&report, || {
        let line = format!("{volume} is now at {}", path.display());
        match &health {
            StorageHealth::Available => line,
            StorageHealth::Unavailable { reason } => format!("{line}, but unavailable: {reason}"),
        }
    })
}
