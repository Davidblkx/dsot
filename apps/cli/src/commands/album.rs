use anyhow::Result;
use clap::Subcommand;
use dsot_core::app::{AlbumSummary, App, ReleaseGroupPatch};
use dsot_core::model::{EntityId, ReleaseGroup};

use super::{composer, print_list, release_group};
use crate::context::{ConfigSources, Context, explain};

#[derive(Debug, Subcommand)]
pub enum AlbumCommand {
    /// List all albums with the release that opens for each of them.
    List,
    /// Set the year an album first came out.
    SetYear {
        #[arg(value_name = "ALBUM_ID")]
        album: EntityId,
        #[arg(required_unless_present = "clear", conflicts_with = "clear")]
        year: Option<i32>,
        /// Go by the dates of the releases again.
        #[arg(long)]
        clear: bool,
    },
    /// Choose the release that opens for an album.
    SetDefault {
        #[arg(value_name = "ALBUM_ID")]
        album: EntityId,
        #[arg(
            value_name = "RELEASE_ID",
            required_unless_present = "clear",
            conflicts_with = "clear"
        )]
        release: Option<EntityId>,
        /// Have no default.
        #[arg(long)]
        clear: bool,
    },
    /// Replace the composers of an album; without any, it has none.
    SetComposers {
        #[arg(value_name = "ALBUM_ID")]
        album: EntityId,
        #[arg(value_name = "COMPOSER_ID")]
        composers: Vec<EntityId>,
    },
}

pub fn line(album: &AlbumSummary) -> String {
    let group = &album.release_group;
    let year = album.effective_year;
    let year = year.map_or_else(String::new, |year| format!(" ({year})"));
    let opens = match (album.effective_release_id, album.release_count) {
        (Some(release), 1) => format!("release {release}"),
        (Some(release), count) => format!("release {release} of {count}"),
        (None, count) => format!("{count} releases"),
    };
    let kind = &group.primary_type;
    format!(
        "{}  {} - {}{year} [{kind}]  {opens}",
        group.id, album.artist_name, group.title
    )
}

pub async fn run(command: AlbumCommand, sources: &ConfigSources, context: &Context) -> Result<()> {
    let app = App::open(sources.options().clone()).map_err(explain)?;
    let patch = match command {
        AlbumCommand::List => return print_list(context, &app.list_albums().await?, line),
        AlbumCommand::SetComposers { album, composers } => {
            let composers = app.set_album_composers(album, composers).await?;
            return print_list(context, &composers, composer::line);
        }
        AlbumCommand::SetYear { album, year, .. } => (
            album,
            ReleaseGroupPatch {
                first_release_year: Some(year),
                ..Default::default()
            },
        ),
        AlbumCommand::SetDefault { album, release, .. } => (
            album,
            ReleaseGroupPatch {
                default_release_id: Some(release),
                ..Default::default()
            },
        ),
    };
    let album: ReleaseGroup = app.update_release_group(patch.0, patch.1).await?;
    context.output.emit(&album, || {
        format!("updated album {}", release_group::line(&album))
    })
}
