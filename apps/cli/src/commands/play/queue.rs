//! Plays a queue, one track after the other.

use anyhow::{Error, Result};
use dsot_core::model::EntityId;
use dsot_core::playback::PreparedTrack;
use dsot_core::storage::{LibraryService, QueueItemDetails, QueueOwner, QueueStep};
use dsot_core::storage::{QueueDetails, StartQueueRequest};

use super::{PlayArgs, audio, play_or_stop};
use crate::context::Context;

/// Give up after so many tracks in a row that cannot be played.
const MAX_FAILURES: usize = 5;

pub async fn run(args: &PlayArgs, context: &Context) -> Result<()> {
    let session = context.open_files()?;
    let started = session.with_library(|library| {
        let owner = QueueOwner {
            device_id: session.storage.endpoint_id().to_string(),
            device_name: context.config.device.name.clone(),
        };
        start(args, library, owner, context)
    });
    session.close().await?;
    let queue = started?;
    let (mut next, mut failures) = (queue.active_item().cloned(), 0);
    let mut step = QueueStep::default();
    while let Some(item) = next {
        step.from = Some(item.id);
        match play_item(&item, args.volume, context).await {
            Ok(false) => return Ok(()),
            Ok(true) => (step.ended, failures) = (true, 0),
            // The track is not repeated then.
            Err(error) => {
                (step.ended, failures) = (false, failures + 1);
                eprintln!("cannot play \"{}\": {error:#}", item.title);
                if failures == MAX_FAILURES {
                    return Err(error);
                }
                next = after(queue.queue.id, step, context).await?;
                if next.is_none() {
                    return Err(error);
                }
                continue;
            }
        }
        next = after(queue.queue.id, step, context).await?;
    }
    Ok(())
}

fn start(
    args: &PlayArgs,
    library: &mut LibraryService<'_>,
    owner: QueueOwner,
    context: &Context,
) -> Result<QueueDetails> {
    if let Some(id) = args.queue {
        return Ok(library.resume_queue(id)?);
    }
    let request = StartQueueRequest {
        playlist_id: args.playlist,
        release_id: args.release,
        ..Default::default()
    };
    Ok(library.start_queue(request, owner, context.config.playback)?)
}

/// Returns `false` if the user stopped it.
async fn play_item(item: &QueueItemDetails, volume: u8, context: &Context) -> Result<bool> {
    let session = context.open_files()?;
    let prepared = tokio::select! {
        prepared = audio::prepare(item.recording_id, &session) => prepared.map(Some),
        stopped = tokio::signal::ctrl_c() => stopped.map(|()| None).map_err(Error::from),
    };
    // Others may use the library while the music plays.
    session.close().await?;
    let prepared: Option<PreparedTrack> = prepared?;
    match prepared {
        Some(prepared) => play_or_stop(prepared, volume, context).await,
        None => Ok(false),
    }
}

/// The queue may have been changed since, even deleted.
async fn after(
    queue: EntityId,
    step: QueueStep,
    context: &Context,
) -> Result<Option<QueueItemDetails>> {
    let session = context.open_files()?;
    let next = session.with_library(|library| {
        if library.get::<dsot_core::model::Queue>(queue)?.is_none() {
            return Ok(None);
        }
        Ok(library.next_queue_item(queue, step)?)
    });
    session.close().await?;
    next
}
