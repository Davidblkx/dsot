use anyhow::Result;
use clap::{Args, Subcommand};
use dsot_core::model::{EntityId, Mbid, Recording, Release, Track};

use super::{delete, print_list, save};
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum TrackCommand {
    /// Place a recording on a release.
    Add(AddArgs),
    /// List tracks.
    List {
        /// Only those of this release.
        #[arg(long)]
        release: Option<EntityId>,
    },
    /// Delete a track.
    Delete { id: EntityId },
}

#[derive(Debug, Args)]
pub struct AddArgs {
    /// Id of the release.
    #[arg(long)]
    release: EntityId,
    /// Id of the recording.
    #[arg(long)]
    recording: EntityId,
    /// Position on the disc, starting at 1.
    #[arg(long)]
    position: u32,
    #[arg(long, default_value_t = 1)]
    disc: u32,
    /// Defaults to the title of the recording.
    #[arg(long)]
    title: Option<String>,
    /// MusicBrainz id.
    #[arg(long)]
    mbid: Option<Mbid>,
}

pub fn line(track: &Track) -> String {
    let (disc, position) = (track.disc_number, track.position);
    format!("{}  {disc}.{position:02} {}", track.id, track.title)
}

pub fn run(command: TrackCommand, context: &Context) -> Result<()> {
    match command {
        TrackCommand::Add(args) => {
            let track = build(args, context)?;
            save(context, "added", &track, line)
        }
        TrackCommand::List { release } => {
            let mut store = context.open_store()?;
            let library = store.library();
            let tracks = match release {
                Some(id) => library.tracks_of(id)?,
                None => library.list()?,
            };
            print_list(context, &tracks, line)
        }
        TrackCommand::Delete { id } => delete::<Track>(context, id),
    }
}

fn build(args: AddArgs, context: &Context) -> Result<Track> {
    let mut store = context.open_store()?;
    let library = store.library();
    library.require::<Release>(args.release)?;
    let recording: Recording = library.require(args.recording)?;
    let title = args.title.unwrap_or(recording.title);
    Ok(Track {
        mbid: args.mbid,
        disc_number: args.disc,
        ..Track::new(args.release, args.recording, args.position, title)
    })
}
