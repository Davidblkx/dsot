use anyhow::{Context as _, Result};
use clap::Subcommand;
use dsot_core::model::{AudioAsset, EntityId};
use serde_json::json;

use super::{FileSession, SourceArgs};
use crate::commands::{fields, format};
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum CacheCommand {
    /// Show the size of the cache.
    Status,
    /// Remove the least recently used downloads that are not pinned.
    Prune {
        /// Size to reduce the cache to, instead of `storage.cache_max_bytes`.
        #[arg(long, value_name = "N")]
        max_bytes: Option<u64>,
    },
}

pub fn run(command: &CacheCommand, context: &Context, session: &FileSession) -> Result<()> {
    let cache = session.storage.cache();
    match command {
        CacheCommand::Status => {
            let status = cache.status()?;
            let size = |files, bytes| Some(format!("{files} files, {}", format::bytes(bytes)));
            context.output.emit(&status, || {
                fields(&[
                    ("Cached", size(status.files, status.bytes)),
                    ("Pinned", size(status.pinned_files, status.pinned_bytes)),
                    ("Limit", Some(format::bytes(status.max_bytes))),
                ])
            })
        }
        CacheCommand::Prune { max_bytes } => {
            let limit = session.storage.config().cache_max_bytes;
            let report = cache.prune(max_bytes.unwrap_or(limit))?;
            for error in &report.errors {
                eprintln!("warning: {error}");
            }
            context.output.emit(&report, || {
                format!(
                    "removed {} files ({}), {} remaining",
                    report.evicted,
                    format::bytes(report.freed_bytes),
                    format::bytes(report.remaining_bytes)
                )
            })
        }
    }
}

/// Without a `source` the asset is only marked.
pub async fn pin(
    id: EntityId,
    source: Option<&SourceArgs>,
    context: &Context,
    session: &FileSession,
) -> Result<()> {
    let fetched = match source {
        Some(source) => {
            let fetched = session.fetch(id, source).await;
            Some(fetched.context("not pinned; use --no-fetch to pin it without a local copy")?)
        }
        None => None,
    };
    session.with_library(|library| Ok(library.pin_asset(id)?))?;
    let path = fetched.map(|fetched| fetched.path);
    let report = json!({ "pinned": id, "path": path });
    context.output.emit(&report, || match &path {
        Some(path) => format!("pinned {id} at {}", path.display()),
        None => format!("pinned {id}"),
    })
}

pub fn unpin(id: EntityId, context: &Context, session: &FileSession) -> Result<()> {
    session.with_library(|library| {
        library.require::<AudioAsset>(id)?;
        Ok(library.unpin_asset(id)?)
    })?;
    context
        .output
        .emit(&json!({ "unpinned": id }), || format!("unpinned {id}"))
}
