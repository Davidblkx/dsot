use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::app::{App, PlaylistDetails, PlaylistInput, PlaylistSummary};
use dsot_core::model::{EntityId, Playlist};
use dsot_core::storage::ListItemDetails;

use super::format::duration;
use super::{fields, print_list, with_children};
use crate::context::{ConfigSources, Context, explain};

#[derive(Debug, Subcommand)]
pub enum PlaylistCommand {
    /// List all playlists.
    List,
    /// Create a playlist.
    Create {
        name: String,
        #[arg(long)]
        description: Option<String>,
        /// What to put in right away.
        #[arg(long = "recording", value_name = "RECORDING_ID")]
        recordings: Vec<EntityId>,
    },
    /// Show what is in a playlist.
    Show { id: EntityId },
    /// Append recordings, or everything on a release.
    Add {
        id: EntityId,
        #[arg(required_unless_present = "release")]
        recordings: Vec<EntityId>,
        #[arg(long, conflicts_with = "recordings", value_name = "RELEASE_ID")]
        release: Option<EntityId>,
    },
    /// Copy a playlist.
    Duplicate {
        id: EntityId,
        /// Name of the copy.
        #[arg(long)]
        name: Option<String>,
    },
    /// Delete a playlist. The recordings and queues stay.
    Delete { id: EntityId },
}

pub fn line(playlist: &Playlist) -> String {
    let note = playlist.description.as_ref();
    let note = note.map_or_else(String::new, |note| format!(" ({note})"));
    format!("{}  {}{note}", playlist.id, playlist.name)
}

fn summary_line(summary: &PlaylistSummary) -> String {
    let (tracks, length) = (summary.track_count, duration(summary.total_duration_ms));
    format!("{}  [{tracks} tracks, {length}]", line(&summary.playlist))
}

pub fn item_line(item: &ListItemDetails) -> String {
    let artist = item.artist.as_ref();
    let artist = artist.map_or_else(String::new, |artist| format!("{artist} – "));
    let length = item.duration_ms.map_or_else(|| "?".to_string(), duration);
    let missing = match item.playable_asset_id {
        Some(_) => "",
        None => "  (no file)",
    };
    format!("{}  {artist}{} ({length}){missing}", item.id, item.title)
}

pub async fn run(
    command: PlaylistCommand,
    sources: &ConfigSources,
    context: &Context,
) -> Result<()> {
    let app = App::open(sources.options().clone()).map_err(explain)?;
    match command {
        PlaylistCommand::List => print_list(context, &app.list_playlists().await?, summary_line),
        PlaylistCommand::Create {
            name,
            description,
            recordings,
        } => {
            let input = PlaylistInput {
                name,
                description,
                recording_ids: recordings,
            };
            changed(context, "created", &app.create_playlist(input).await?)
        }
        PlaylistCommand::Show { id } => show(context, &app.playlist(id).await?),
        PlaylistCommand::Add {
            id,
            recordings,
            release,
        } => {
            let details = match release {
                Some(release) => app.add_release_to_playlist(id, release).await?,
                None if recordings.is_empty() => bail!("there is nothing to add"),
                None => app.add_to_playlist(id, recordings).await?,
            };
            changed(context, "changed", &details)
        }
        PlaylistCommand::Duplicate { id, name } => {
            changed(context, "created", &app.duplicate_playlist(id, name).await?)
        }
        PlaylistCommand::Delete { id } => {
            app.delete_playlist(id).await?;
            let deleted = serde_json::json!({ "deleted": id });
            context
                .output
                .emit(&deleted, || format!("deleted playlist {id}"))
        }
    }
}

pub fn changed(context: &Context, verb: &str, details: &PlaylistDetails) -> Result<()> {
    context.output.emit(details, || {
        let (line, count) = (line(&details.playlist), details.items.len());
        format!("{verb} playlist {line}  [{count} tracks]")
    })
}

fn show(context: &Context, details: &PlaylistDetails) -> Result<()> {
    context.output.emit(details, || {
        let playlist = &details.playlist;
        let header = fields(&[
            ("Id", Some(playlist.id.to_string())),
            ("Name", Some(playlist.name.clone())),
            ("Description", playlist.description.clone()),
        ]);
        with_children(header, "Tracks", &details.items, item_line)
    })
}
