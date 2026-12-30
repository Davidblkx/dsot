use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::files::{
    LocalStorage, MirrorMonitor, MirrorReport, StorageHealth, StorageStatus, mirror_storages,
    mirror_targets, remap_local_volume, storage_status,
};
use serde_json::json;

use super::print_list;
use crate::context::{ConfigSources, Context};

#[derive(Debug, Subcommand)]
pub enum StorageCommand {
    /// List every storage in the order it is tried, and whether it is usable.
    Status,
    /// Copy every file of the library to storages that lack it, once.
    Mirror {
        /// Name of a managed storage; all with `auto_mirror` if omitted.
        #[arg(long, value_name = "NAME")]
        volume: Option<String>,
    },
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
        StorageCommand::Mirror { volume } => mirror(volume.as_deref(), context).await,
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
            "{:>3}  {}  {}, {}{location}  {health}{}",
            row.priority,
            row.name,
            row.kind,
            row.mode,
            describe_mirroring(row)
        )
    })
}

fn describe_mirroring(row: &StorageStatus) -> String {
    match row.mirror_pending {
        None => String::new(),
        Some(0) => "  mirrors everything".to_string(),
        Some(pending) => format!("  mirrors everything, {pending} pending"),
    }
}

async fn mirror(volume: Option<&str>, context: &Context) -> Result<()> {
    let targets = mirror_targets(&context.config.storage, volume)?;
    if targets.is_empty() {
        bail!(
            "no storage has `auto_mirror = true` in the configuration; \
             set it, or name a storage with --volume"
        );
    }
    let session = context.open_files()?;
    let monitor = MirrorMonitor::default();
    let peers = session.mirror_peers()?;
    let report = mirror_storages(&session.storage, peers, &targets, &monitor).await;
    session.close().await?;
    let report = report?;
    context.output.emit(&report, || describe_report(&report))?;
    if !report.errors.is_empty() {
        bail!("{} problem(s) while mirroring", report.errors.len());
    }
    Ok(())
}

fn describe_report(report: &MirrorReport) -> String {
    let mut lines = vec![format!(
        "{} copied ({} bytes) to {}, {} not available right now",
        report.completed,
        report.bytes_transferred,
        report.volumes.join(", "),
        report.skipped
    )];
    if !report.failed_peers.is_empty() {
        lines.push(format!("offline: {}", report.failed_peers.join(", ")));
    }
    for error in &report.errors {
        lines.push(format!("failed {}: {}", error.item, error.reason));
    }
    lines.join("\n")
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
