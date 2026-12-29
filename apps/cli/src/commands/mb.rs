use anyhow::Result;
use clap::{Subcommand, ValueEnum};
use dsot_core::model::Mbid;
use dsot_core::musicbrainz::{self, CatalogKind, LiveProvider, SearchHit};

use super::{artist, print_list, recording, release, release_group};
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum MbCommand {
    /// Search MusicBrainz.
    Search {
        #[arg(value_enum)]
        kind: Kind,
        query: String,
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=100))]
        limit: u32,
    },
    /// Import an entity, or update it if it was imported before.
    Import {
        #[arg(value_enum)]
        kind: Kind,
        mbid: Mbid,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Kind {
    Artist,
    ReleaseGroup,
    Release,
    Recording,
}

impl From<Kind> for CatalogKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Artist => Self::Artist,
            Kind::ReleaseGroup => Self::ReleaseGroup,
            Kind::Release => Self::Release,
            Kind::Recording => Self::Recording,
        }
    }
}

pub async fn run(command: MbCommand, context: &Context) -> Result<()> {
    let provider = LiveProvider::new(context.config.musicbrainz.contact.as_deref())?;
    match command {
        MbCommand::Search { kind, query, limit } => {
            let hits = musicbrainz::search(&provider, kind.into(), &query, limit).await?;
            print_list(context, &hits, hit_line)
        }
        MbCommand::Import { kind, mbid } => import(context, &provider, kind, mbid).await,
    }
}

fn hit_line(hit: &SearchHit) -> String {
    let artist = hit.artist.as_ref();
    let artist = artist.map_or_else(String::new, |name| format!(" - {name}"));
    let detail = hit.detail.as_ref();
    let detail = detail.map_or_else(String::new, |text| format!(" ({text})"));
    format!("{}  {}{artist}{detail}", hit.mbid, hit.name)
}

async fn import(context: &Context, provider: &LiveProvider, kind: Kind, mbid: Mbid) -> Result<()> {
    let mut store = context.open_store()?;
    let output = context.output;
    match kind {
        Kind::Artist => {
            let item = musicbrainz::import_artist(&mut store, provider, mbid).await?;
            output.emit(&item, || format!("imported artist {}", artist::line(&item)))
        }
        Kind::ReleaseGroup => {
            let item = musicbrainz::import_release_group(&mut store, provider, mbid).await?;
            let line = || format!("imported release group {}", release_group::line(&item));
            output.emit(&item, line)
        }
        Kind::Release => {
            let item = musicbrainz::import_release(&mut store, provider, mbid).await?;
            output.emit(&item, || {
                format!("imported release {}", release::line(&item))
            })
        }
        Kind::Recording => {
            let item = musicbrainz::import_recording(&mut store, provider, mbid).await?;
            let line = || format!("imported recording {}", recording::line(&item));
            output.emit(&item, line)
        }
    }
}
