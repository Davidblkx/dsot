mod curate;

use anyhow::Result;
use clap::{Args, Subcommand};
use dsot_core::model::{Artist, ArtistAlias, EntityId, Mbid, ReleaseGroup};
use serde::Serialize;

use super::{delete, fields, non_empty, print_list, release_group, save, with_children};
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum ArtistCommand {
    /// Add an artist.
    Add {
        name: String,
        #[command(flatten)]
        details: Details,
    },
    /// List all artists.
    List,
    /// Show an artist with its aliases and release groups.
    Show { id: EntityId },
    /// Change some fields; an empty value clears an optional one.
    Update {
        id: EntityId,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        details: Details,
    },
    /// Delete an artist.
    Delete { id: EntityId },
    /// Add an alternative name.
    AliasAdd { artist_id: EntityId, name: String },
    /// List artists that may be the same.
    Duplicates,
    /// Turn artists into one. Files on disk stay as they are.
    Merge {
        /// The artist that stays.
        #[arg(value_name = "TARGET_ID")]
        target: EntityId,
        /// Artists that become part of it.
        #[arg(value_name = "SOURCE_ID", required = true)]
        sources: Vec<EntityId>,
    },
    /// Complete an artist with data from online catalogs.
    Enrich(curate::EnrichArgs),
}

#[derive(Debug, Args)]
pub struct Details {
    /// Name used for sorting, e.g. "Bowie, David".
    #[arg(long)]
    sort_name: Option<String>,
    /// Short note to tell apart artists with the same name.
    #[arg(long)]
    disambiguation: Option<String>,
    /// MusicBrainz id.
    #[arg(long)]
    mbid: Option<Mbid>,
}

impl Details {
    fn apply(self, artist: &mut Artist) {
        if let Some(value) = self.sort_name {
            artist.sort_name = non_empty(value);
        }
        if let Some(value) = self.disambiguation {
            artist.disambiguation = non_empty(value);
        }
        artist.mbid = self.mbid.or(artist.mbid);
    }
}

#[derive(Serialize)]
struct ArtistView {
    #[serde(flatten)]
    artist: Artist,
    aliases: Vec<ArtistAlias>,
    release_groups: Vec<ReleaseGroup>,
}

pub fn line(artist: &Artist) -> String {
    let note = artist.disambiguation.as_ref();
    let note = note.map_or_else(String::new, |note| format!(" ({note})"));
    format!("{}  {}{note}", artist.id, artist.name)
}

pub async fn run(command: ArtistCommand, context: &Context) -> Result<()> {
    match command {
        ArtistCommand::Add { name, details } => {
            let mut artist = Artist::new(name);
            details.apply(&mut artist);
            save(context, "added", &artist, line)
        }
        ArtistCommand::List => {
            let artists = context.open_store()?.library().list()?;
            print_list(context, &artists, line)
        }
        ArtistCommand::Show { id } => show(context, id),
        ArtistCommand::Update { id, name, details } => {
            let mut artist: Artist = context.open_store()?.library().require(id)?;
            artist.name = name.unwrap_or(artist.name);
            details.apply(&mut artist);
            save(context, "updated", &artist, line)
        }
        ArtistCommand::Delete { id } => delete::<Artist>(context, id),
        ArtistCommand::Duplicates => curate::duplicates(context),
        ArtistCommand::Merge { target, sources } => curate::merge(target, sources, context),
        ArtistCommand::Enrich(args) => curate::enrich(args, context).await,
        ArtistCommand::AliasAdd { artist_id, name } => {
            context
                .open_store()?
                .library()
                .require::<Artist>(artist_id)?;
            let alias = ArtistAlias::new(artist_id, name);
            save(context, "added", &alias, |alias| alias.name.clone())
        }
    }
}

fn show(context: &Context, id: EntityId) -> Result<()> {
    let mut store = context.open_store()?;
    let library = store.library();
    let view = ArtistView {
        artist: library.require(id)?,
        aliases: library.aliases_of(id)?,
        release_groups: library.release_groups_of(id)?,
    };
    context.output.emit(&view, || {
        let artist = &view.artist;
        let aliases: Vec<_> = view.aliases.iter().map(|a| a.name.as_str()).collect();
        let header = fields(&[
            ("Id", Some(id.to_string())),
            ("Name", Some(artist.name.clone())),
            ("Sort name", artist.sort_name.clone()),
            ("Disambiguation", artist.disambiguation.clone()),
            ("MusicBrainz", artist.mbid.map(|mbid| mbid.to_string())),
            ("Aliases", non_empty(aliases.join(", "))),
        ]);
        with_children(
            header,
            "Release groups",
            &view.release_groups,
            release_group::line,
        )
    })
}
