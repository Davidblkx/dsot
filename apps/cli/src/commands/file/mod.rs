//! `dsot file`: index, fetch and copy audio files.

mod cache;
mod query;
mod scan;
mod session;
mod transfer;

use anyhow::Result;
use clap::Subcommand;
use dsot_core::model::EntityId;

use crate::context::Context;
pub use session::{FileSession, PeerArgs, SourceArgs};

#[derive(Debug, Subcommand)]
pub enum FileCommand {
    /// Index the audio files of local volumes without modifying them.
    Scan(scan::ScanArgs),
    /// List known audio files, wherever they are.
    List(query::ListArgs),
    /// Show an asset and all its known copies.
    Show { asset: EntityId },
    /// Keep an asset on this device, downloading it if necessary.
    Pin {
        asset: EntityId,
        #[command(flatten)]
        source: SourceArgs,
        /// Only mark it, for example while offline.
        #[arg(long, conflicts_with_all = ["peer", "backend"])]
        no_fetch: bool,
    },
    /// Allow a downloaded asset to be removed from the cache again.
    Unpin { asset: EntityId },
    /// Inspect and shrink the download cache.
    #[command(subcommand)]
    Cache(cache::CacheCommand),
    /// Get a local copy from the best available storage.
    Fetch {
        asset: EntityId,
        #[command(flatten)]
        source: SourceArgs,
    },
    /// Copy an asset to a managed storage.
    Upload {
        asset: EntityId,
        /// Name of a local volume or S3 backend.
        #[arg(long, value_name = "STORAGE")]
        to: String,
    },
    /// Delete the copy of an asset from a managed storage.
    RemoveCopy {
        asset: EntityId,
        /// Name of a local volume or S3 backend.
        #[arg(long, value_name = "STORAGE")]
        from: String,
    },
    /// Copy many assets to a managed storage, such as a music player.
    SyncTo(transfer::SyncToArgs),
}

pub async fn run(command: FileCommand, context: &Context) -> Result<()> {
    let session = context.open_files()?;
    let result = dispatch(command, context, &session).await;
    session.close().await?;
    result
}

async fn dispatch(command: FileCommand, context: &Context, session: &FileSession) -> Result<()> {
    match command {
        FileCommand::Scan(args) => scan::run(&args, context, session),
        FileCommand::List(args) => query::list(&args, context, session).await,
        FileCommand::Show { asset } => query::show(asset, context, session).await,
        FileCommand::Pin {
            asset,
            source,
            no_fetch,
        } => {
            let source = (!no_fetch).then_some(&source);
            cache::pin(asset, source, context, session).await
        }
        FileCommand::Unpin { asset } => cache::unpin(asset, context, session),
        FileCommand::Cache(command) => cache::run(&command, context, session),
        FileCommand::Fetch { asset, source } => {
            transfer::fetch(asset, &source, context, session).await
        }
        FileCommand::Upload { asset, to } => transfer::upload(asset, &to, context, session).await,
        FileCommand::RemoveCopy { asset, from } => {
            transfer::remove(asset, &from, context, session).await
        }
        FileCommand::SyncTo(args) => transfer::sync_to(&args, context, session).await,
    }
}
