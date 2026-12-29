use anyhow::{Result, bail};
use clap::Args;
use dsot_core::files::{
    AssetSelector, SyncToOptions, SyncToReport, remove_copy, sync_to_storage, upload_asset,
};
use dsot_core::model::{Artist, EntityId, Release};
use serde_json::json;

use super::{FileSession, PeerArgs, SourceArgs};
use crate::context::Context;

#[derive(Debug, Args)]
pub struct SyncToArgs {
    /// Name of a local volume or S3 backend.
    storage: String,
    /// Every known asset (default).
    #[arg(long, group = "selection")]
    all: bool,
    /// Assets pinned on this device.
    #[arg(long, group = "selection")]
    pinned: bool,
    /// Assets of an artist.
    #[arg(long, value_name = "ID", group = "selection")]
    artist: Option<EntityId>,
    /// Assets of a release.
    #[arg(long, value_name = "ID", group = "selection")]
    release: Option<EntityId>,
    /// Also remove copies of other assets, except the last copy of an asset.
    #[arg(long)]
    delete: bool,
    #[command(flatten)]
    peer: PeerArgs,
}

pub async fn fetch(
    id: EntityId,
    source: &SourceArgs,
    context: &Context,
    session: &FileSession,
) -> Result<()> {
    let fetched = session.fetch(id, source).await?;
    let report = json!({
        "asset": id,
        "path": fetched.path,
        "source": fetched.source,
        "downloaded": fetched.downloaded,
    });
    context
        .output
        .emit(&report, || fetched.path.display().to_string())
}

pub async fn upload(
    id: EntityId,
    storage: &str,
    context: &Context,
    session: &FileSession,
) -> Result<()> {
    let target = session.target(storage)?;
    let fetcher = session.fetcher(&PeerArgs::default())?;
    let locator = upload_asset(&fetcher, &*target, id).await?;
    let report = json!({ "asset": id, "storage": storage, "locator": locator });
    context
        .output
        .emit(&report, || format!("{storage} has {locator}"))
}

pub async fn remove(
    id: EntityId,
    storage: &str,
    context: &Context,
    session: &FileSession,
) -> Result<()> {
    let target = session.target(storage)?;
    remove_copy(&session.storage, &*target, id).await?;
    let report = json!({ "asset": id, "removed_from": storage });
    context
        .output
        .emit(&report, || format!("removed {id} from {storage}"))
}

pub async fn sync_to(args: &SyncToArgs, context: &Context, session: &FileSession) -> Result<()> {
    let target = session.target(&args.storage)?;
    let options = SyncToOptions {
        selector: selector(args, session)?,
        delete_orphans: args.delete,
    };
    let fetcher = session.fetcher(&args.peer)?;
    let report = sync_to_storage(&fetcher, &*target, options).await?;
    context.output.emit(&report, || describe(&report))?;
    if !report.errors.is_empty() {
        bail!("{} file(s) failed", report.errors.len());
    }
    Ok(())
}

fn selector(args: &SyncToArgs, session: &FileSession) -> Result<AssetSelector> {
    // A mistyped id must not select nothing: `--delete` would remove everything.
    session.with_library(|library| {
        if let Some(id) = args.artist {
            library.require::<Artist>(id)?;
            return Ok(AssetSelector::Artist(id));
        }
        if let Some(id) = args.release {
            library.require::<Release>(id)?;
            return Ok(AssetSelector::Release(id));
        }
        Ok(if args.pinned {
            AssetSelector::Pinned
        } else {
            AssetSelector::All
        })
    })
}

fn describe(report: &SyncToReport) -> String {
    let mut lines = vec![format!(
        "{} copied, {} already there, {} deleted",
        report.copied, report.already_present, report.deleted
    )];
    if report.kept_last_copies > 0 {
        lines.push(format!(
            "{} kept because no other copy is known",
            report.kept_last_copies
        ));
    }
    for skipped in &report.skipped_unavailable {
        lines.push(format!("skipped {}: {}", skipped.item, skipped.reason));
    }
    for error in &report.errors {
        lines.push(format!("failed {}: {}", error.item, error.reason));
    }
    lines.join("\n")
}
