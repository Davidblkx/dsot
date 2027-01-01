use anyhow::Result;
use clap::Subcommand;
use dsot_core::app::{App, QueueDetails, QueueSummary};
use dsot_core::model::{EntityId, Queue};

use super::format::duration;
use super::{fields, playlist, print_list, with_children};
use crate::context::{ConfigSources, Context, explain};

#[derive(Debug, Subcommand)]
pub enum QueueCommand {
    /// List the queues of all devices.
    List,
    /// Show what is in a queue.
    Show {
        /// By default the one that this device uses.
        id: Option<EntityId>,
    },
    /// Use a queue on this device, without playing it. See `dsot play --queue`.
    Resume { id: EntityId },
    /// Put everything after the current track in a random order.
    Shuffle { id: EntityId },
    /// Make a queue the same as a playlist, except for the current track.
    SyncToPlaylist { id: EntityId, playlist: EntityId },
    /// Create a playlist with what is in a queue.
    SaveAsPlaylist { id: EntityId, name: String },
    /// Delete a queue.
    Delete { id: EntityId },
}

/// Name, device and whether that one still uses it.
fn line(queue: &Queue) -> String {
    let name = queue.name.as_deref().unwrap_or("Queue");
    let live = if queue.live { ", in use" } else { "" };
    format!("{}  {name}  on {}{live}", queue.id, queue.device_name)
}

fn summary_line(summary: &QueueSummary) -> String {
    let (tracks, length) = (summary.track_count, duration(summary.total_duration_ms));
    let here = if summary.is_active_here {
        "  (here)"
    } else {
        ""
    };
    let line = line(&summary.queue);
    format!("{line}  [{tracks} tracks, {length}]{here}")
}

pub async fn run(command: QueueCommand, sources: &ConfigSources, context: &Context) -> Result<()> {
    let app = App::open(sources.options().clone()).map_err(explain)?;
    match command {
        QueueCommand::List => print_list(context, &app.list_queues().await?, summary_line),
        QueueCommand::Show { id: Some(id) } => show(context, &app.queue(id).await?),
        QueueCommand::Show { id: None } => match app.active_queue().await? {
            Some(details) => show(context, &details),
            None => context.output.emit(&serde_json::Value::Null, || {
                "this device has no queue; start one with `dsot play`".to_string()
            }),
        },
        QueueCommand::Resume { id } => show(context, &app.resume_queue(id).await?),
        QueueCommand::Shuffle { id } => show(context, &app.shuffle_queue(id).await?),
        QueueCommand::SyncToPlaylist { id, playlist } => {
            show(context, &app.sync_queue_to_playlist(id, playlist).await?)
        }
        QueueCommand::SaveAsPlaylist { id, name } => {
            let details = app.save_queue_as_playlist(id, name).await?;
            playlist::changed(context, "created", &details)
        }
        QueueCommand::Delete { id } => {
            app.delete_queue(id).await?;
            let deleted = serde_json::json!({ "deleted": id });
            context
                .output
                .emit(&deleted, || format!("deleted queue {id}"))
        }
    }
}

fn show(context: &Context, details: &QueueDetails) -> Result<()> {
    context.output.emit(details, || {
        let queue = &details.queue;
        let current = details.active_item().map(|item| item.title.clone());
        let header = fields(&[
            ("Id", Some(queue.id.to_string())),
            ("Name", queue.name.clone()),
            ("Device", Some(queue.device_name.clone())),
            ("In use", queue.live.then(|| "yes".to_string())),
            ("Loop", Some(queue.loop_mode.to_string())),
            ("Current track", current),
        ]);
        with_children(header, "Tracks", &details.items, playlist::item_line)
    })
}
