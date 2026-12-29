use std::collections::HashSet;
use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use dsot_core::model::{
    AudioAsset, BackendKind, EntityId, FileLocation, LocalFile, PairedDevice, Recording,
};
use serde::Serialize;

use super::FileSession;
use crate::commands::{fields, format, print_list};
use crate::context::Context;

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Only files of this recording.
    #[arg(long, value_name = "ID")]
    recording: Option<EntityId>,
    /// Only files that can be played on this device right now.
    #[arg(long)]
    local_only: bool,
    /// Only pinned files.
    #[arg(long)]
    pinned: bool,
}

#[derive(Debug, Serialize)]
struct Row {
    #[serde(flatten)]
    asset: AudioAsset,
    title: Option<String>,
    local: bool,
    pinned: bool,
}

pub async fn list(args: &ListArgs, context: &Context, session: &FileSession) -> Result<()> {
    let (assets, pins) = session.with_library(|library| {
        let assets = match args.recording {
            Some(id) => {
                library.require::<Recording>(id)?;
                library.assets_of(id)?
            }
            None => library.list()?,
        };
        let pins = library.list_pins()?;
        let pins: HashSet<_> = pins.into_iter().map(|pin| pin.asset_id).collect();
        Ok((assets, pins))
    })?;
    let mut rows = Vec::new();
    for asset in assets {
        let pinned = pins.contains(&asset.id);
        if args.pinned && !pinned {
            continue;
        }
        let local = !session.storage.copies(&asset.blake3).await?.is_empty();
        if args.local_only && !local {
            continue;
        }
        rows.push(Row {
            title: title(session, &asset)?,
            local,
            pinned,
            asset,
        });
    }
    print_list(context, &rows, |row| {
        let title = row.title.as_deref().unwrap_or("(unknown)");
        let mut notes = vec![properties(&row.asset)];
        if !row.local {
            notes.push("not on this device".to_string());
        }
        if row.pinned {
            notes.push("pinned".to_string());
        }
        format!("{}  {title} ({})", row.asset.id, notes.join(", "))
    })
}

fn title(session: &FileSession, asset: &AudioAsset) -> Result<Option<String>> {
    let Some(id) = asset.recording_id else {
        return Ok(None);
    };
    let recording = session.with_library(|library| Ok(library.get::<Recording>(id)?))?;
    Ok(recording.map(|recording| recording.title))
}

/// `flac, 3:45, 940 kbps, 25.2 MiB`
fn properties(asset: &AudioAsset) -> String {
    let parts = [
        Some(asset.codec.to_string()),
        asset.duration_ms.map(format::duration),
        asset.bitrate_kbps.map(|rate| format!("{rate} kbps")),
        Some(format::bytes(asset.byte_size)),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

#[derive(Debug, Serialize)]
struct LocalCopy {
    #[serde(flatten)]
    file: LocalFile,
    /// Only known while the file is available.
    path: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
struct Details {
    asset: AudioAsset,
    title: Option<String>,
    pinned: bool,
    local_files: Vec<LocalCopy>,
    locations: Vec<FileLocation>,
}

pub async fn show(id: EntityId, context: &Context, session: &FileSession) -> Result<()> {
    let (asset, pinned, files, locations, devices) = session.with_library(|library| {
        let asset: AudioAsset = library.require(id)?;
        let files = library.local_files_by_blake3(&asset.blake3)?;
        let mut locations = library.locations_of(id)?;
        locations.retain(|location| location.holds(&asset.blake3));
        let devices: Vec<PairedDevice> = library.list()?;
        Ok((asset, library.is_pinned(id)?, files, locations, devices))
    })?;
    let available = session.storage.copies(&asset.blake3).await?;
    let local_files = files.into_iter().map(|file| {
        let copy = available.iter().find(|copy| {
            (&copy.file.volume_name, &copy.file.rel_path) == (&file.volume_name, &file.rel_path)
        });
        let path = copy.map(|copy| copy.path.clone());
        LocalCopy { file, path }
    });
    let details = Details {
        title: title(session, &asset)?,
        pinned,
        local_files: local_files.collect(),
        locations,
        asset,
    };
    context
        .output
        .emit(&details, || describe(&details, session, &devices))
}

fn describe(details: &Details, session: &FileSession, devices: &[PairedDevice]) -> String {
    let asset = &details.asset;
    let quality = |value: Option<u32>, unit: &str| value.map(|value| format!("{value} {unit}"));
    let mut lines = vec![fields(&[
        ("Id", Some(asset.id.to_string())),
        ("Title", details.title.clone()),
        ("Recording", asset.recording_id.map(|id| id.to_string())),
        ("Format", Some(properties(asset))),
        ("Sample rate", quality(asset.sample_rate_hz, "Hz")),
        ("Channels", asset.channels.map(|count| count.to_string())),
        ("BLAKE3", Some(asset.blake3.clone())),
        ("Pinned", details.pinned.then(|| "yes".to_string())),
    ])];
    let mut copies = Vec::new();
    for copy in &details.local_files {
        let place = match &copy.path {
            Some(path) => path.display().to_string(),
            None => format!("{} (unavailable)", copy.file.rel_path),
        };
        copies.push(format!("  {}: {place}", copy.file.volume_name));
    }
    let own = session.storage.endpoint_id();
    for location in &details.locations {
        let reference = &location.backend_ref;
        copies.push(match location.backend_kind {
            BackendKind::Peer if reference == own => continue,
            BackendKind::Peer => {
                let device = devices.iter().find(|d| &d.endpoint_id == reference);
                let name = device.map_or(reference, |device| &device.name);
                format!("  device {name}")
            }
            _ => format!("  {reference}: {}", location.locator),
        });
    }
    if copies.is_empty() {
        copies.push("  none known".to_string());
    }
    lines.push("Copies:".to_string());
    lines.extend(copies);
    lines.join("\n")
}
