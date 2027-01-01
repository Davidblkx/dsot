use anyhow::Result;
use clap::{Args, Subcommand};
use dsot_core::model::{EntityId, Mbid, Release, ReleaseGroup, Track};
use serde::Serialize;

use super::{delete, edition, fields, print_list, save, track, with_children};
use crate::context::{ConfigSources, Context};

#[derive(Debug, Subcommand)]
pub enum ReleaseCommand {
    /// Add a release.
    Add(AddArgs),
    /// List releases.
    List {
        /// Only those of this release group.
        #[arg(long)]
        release_group: Option<EntityId>,
    },
    /// Show a release with its tracks.
    Show { id: EntityId },
    /// Delete a release.
    Delete { id: EntityId },
    /// Add another edition of the album that plays the files of this release.
    CreateEdition(edition::CreateEditionArgs),
}

#[derive(Debug, Args)]
pub struct AddArgs {
    title: String,
    /// Id of the release group.
    #[arg(long)]
    release_group: EntityId,
    #[arg(long)]
    barcode: Option<String>,
    /// YYYY, YYYY-MM or YYYY-MM-DD.
    #[arg(long)]
    date: Option<String>,
    /// CD, Vinyl, Digital Media…
    #[arg(long)]
    format: Option<String>,
    #[arg(long)]
    label: Option<String>,
    /// MusicBrainz id.
    #[arg(long)]
    mbid: Option<Mbid>,
}

#[derive(Serialize)]
struct ReleaseView {
    #[serde(flatten)]
    release: Release,
    tracks: Vec<Track>,
}

pub fn line(release: &Release) -> String {
    let details = [
        &release.release_date,
        &release.country,
        &release.format,
        &release.label,
    ];
    let details = details.into_iter().flatten().map(String::as_str);
    let details = details.chain(release.is_virtual().then_some("virtual edition"));
    let details: Vec<_> = details.collect();
    let details = match details.as_slice() {
        [] => String::new(),
        some => format!(" ({})", some.join(", ")),
    };
    format!("{}  {}{details}", release.id, release.title)
}

pub async fn run(
    command: ReleaseCommand,
    sources: &ConfigSources,
    context: &Context,
) -> Result<()> {
    match command {
        ReleaseCommand::Add(args) => {
            let group = args.release_group;
            context
                .open_store()?
                .library()
                .require::<ReleaseGroup>(group)?;
            let release = Release {
                mbid: args.mbid,
                barcode: args.barcode,
                release_date: args.date,
                format: args.format,
                label: args.label,
                ..Release::new(group, args.title)
            };
            save(context, "added", &release, line)
        }
        ReleaseCommand::List { release_group } => {
            let mut store = context.open_store()?;
            let library = store.library();
            let releases = match release_group {
                Some(id) => library.releases_of(id)?,
                None => library.list()?,
            };
            print_list(context, &releases, line)
        }
        ReleaseCommand::Show { id } => show(context, id),
        ReleaseCommand::Delete { id } => delete::<Release>(context, id),
        ReleaseCommand::CreateEdition(args) => edition::create(args, sources, context).await,
    }
}

fn show(context: &Context, id: EntityId) -> Result<()> {
    let mut store = context.open_store()?;
    let library = store.library();
    let view = ReleaseView {
        release: library.require(id)?,
        tracks: library.tracks_of(id)?,
    };
    context.output.emit(&view, || {
        let release = &view.release;
        let header = fields(&[
            ("Id", Some(id.to_string())),
            ("Title", Some(release.title.clone())),
            ("Date", release.release_date.clone()),
            ("Country", release.country.clone()),
            ("Format", release.format.clone()),
            ("Label", release.label.clone()),
            ("Barcode", release.barcode.clone()),
            ("MusicBrainz", release.mbid.map(|mbid| mbid.to_string())),
            (
                "Uses files of release",
                release.derived_from_release_id.map(|id| id.to_string()),
            ),
        ]);
        with_children(header, "Tracks", &view.tracks, track::line)
    })
}
