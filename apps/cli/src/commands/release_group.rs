use anyhow::Result;
use clap::Subcommand;
use dsot_core::model::{Artist, EntityId, Mbid, Release, ReleaseGroup, ReleaseGroupType};
use serde::Serialize;

use super::{delete, fields, print_list, release, save, with_children};
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum ReleaseGroupCommand {
    /// Add a release group.
    Add {
        title: String,
        /// Id of the artist.
        #[arg(long)]
        artist: EntityId,
        /// album, single, ep, broadcast, live, other…
        #[arg(long = "type", value_name = "TYPE")]
        primary_type: Option<String>,
        /// MusicBrainz id.
        #[arg(long)]
        mbid: Option<Mbid>,
    },
    /// List release groups.
    List {
        /// Only those of this artist.
        #[arg(long)]
        artist: Option<EntityId>,
    },
    /// Show a release group with its releases.
    Show { id: EntityId },
    /// Delete a release group.
    Delete { id: EntityId },
}

#[derive(Serialize)]
struct ReleaseGroupView {
    #[serde(flatten)]
    release_group: ReleaseGroup,
    releases: Vec<Release>,
}

pub fn line(group: &ReleaseGroup) -> String {
    format!("{}  {} [{}]", group.id, group.title, group.primary_type)
}

pub fn run(command: ReleaseGroupCommand, context: &Context) -> Result<()> {
    match command {
        ReleaseGroupCommand::Add {
            title,
            artist,
            primary_type,
            mbid,
        } => {
            context.open_store()?.library().require::<Artist>(artist)?;
            let mut group = ReleaseGroup::new(artist, title);
            group.mbid = mbid;
            if let Some(name) = primary_type {
                group.primary_type = ReleaseGroupType::from_str_lossless(&name.to_lowercase());
            }
            save(context, "added", &group, line)
        }
        ReleaseGroupCommand::List { artist } => {
            let mut store = context.open_store()?;
            let library = store.library();
            let groups = match artist {
                Some(id) => library.release_groups_of(id)?,
                None => library.list()?,
            };
            print_list(context, &groups, line)
        }
        ReleaseGroupCommand::Show { id } => show(context, id),
        ReleaseGroupCommand::Delete { id } => delete::<ReleaseGroup>(context, id),
    }
}

fn show(context: &Context, id: EntityId) -> Result<()> {
    let mut store = context.open_store()?;
    let library = store.library();
    let view = ReleaseGroupView {
        release_group: library.require(id)?,
        releases: library.releases_of(id)?,
    };
    // References are soft: the artist may have been deleted.
    let artist: Option<Artist> = library.get(view.release_group.artist_id)?;
    context.output.emit(&view, || {
        let group = &view.release_group;
        let header = fields(&[
            ("Id", Some(id.to_string())),
            ("Title", Some(group.title.clone())),
            ("Type", Some(group.primary_type.to_string())),
            (
                "Year",
                group.first_release_year.map(|year| year.to_string()),
            ),
            (
                "Default release",
                group.default_release_id.map(|id| id.to_string()),
            ),
            ("Artist", artist.map(|artist| artist.name)),
            ("MusicBrainz", group.mbid.map(|mbid| mbid.to_string())),
        ]);
        with_children(header, "Releases", &view.releases, release::line)
    })
}
