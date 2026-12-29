use anyhow::Result;
use clap::Subcommand;
use dsot_core::model::{EntityId, Mbid, Recording};

use super::{delete, fields, format, print_list, save};
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum RecordingCommand {
    /// Add a recording.
    Add {
        title: String,
        /// Duration in milliseconds.
        #[arg(long)]
        duration_ms: Option<u64>,
        #[arg(long)]
        isrc: Option<String>,
        /// MusicBrainz id.
        #[arg(long)]
        mbid: Option<Mbid>,
    },
    /// List all recordings.
    List,
    /// Show a recording.
    Show { id: EntityId },
    /// Delete a recording.
    Delete { id: EntityId },
}

fn duration(recording: &Recording) -> Option<String> {
    recording.duration_ms.map(format::duration)
}

pub fn line(recording: &Recording) -> String {
    let duration = duration(recording).map_or_else(String::new, |text| format!(" ({text})"));
    format!("{}  {}{duration}", recording.id, recording.title)
}

pub fn run(command: RecordingCommand, context: &Context) -> Result<()> {
    match command {
        RecordingCommand::Add {
            title,
            duration_ms,
            isrc,
            mbid,
        } => {
            let recording = Recording {
                mbid,
                duration_ms,
                isrc,
                ..Recording::new(title)
            };
            save(context, "added", &recording, line)
        }
        RecordingCommand::List => {
            let recordings = context.open_store()?.library().list()?;
            print_list(context, &recordings, line)
        }
        RecordingCommand::Show { id } => {
            let recording: Recording = context.open_store()?.library().require(id)?;
            context.output.emit(&recording, || {
                fields(&[
                    ("Id", Some(id.to_string())),
                    ("Title", Some(recording.title.clone())),
                    ("Artist id", recording.artist_id.map(|id| id.to_string())),
                    ("Duration", duration(&recording)),
                    ("ISRC", recording.isrc.clone()),
                    ("MusicBrainz", recording.mbid.map(|mbid| mbid.to_string())),
                ])
            })
        }
        RecordingCommand::Delete { id } => delete::<Recording>(context, id),
    }
}
