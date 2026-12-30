use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::files::{LocalStorage, StorageHealth, remap_local_volume, storage_status};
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

async fn status(context: &Context) -> Result<()> {
    let session = context.open_files()?;
    let rows = storage_status(&session.storage, &context.config.network).await;
    session.close().await?;
    print_list(context, &rows?, |row| {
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
