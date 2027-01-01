use anyhow::Result;
use clap::Subcommand;
use dsot_core::app::{App, ComposerInput, ComposerSummary};
use dsot_core::model::{Composer, EntityId, Mbid};

use super::{album, fields, print_list, with_children};
use crate::context::{ConfigSources, Context, explain};

#[derive(Debug, Subcommand)]
pub enum ComposerCommand {
    /// List all composers.
    List,
    /// Add a composer.
    Add {
        name: String,
        /// Name used for sorting, e.g. "Chopin, Frédéric".
        #[arg(long)]
        sort_name: Option<String>,
        /// Short note to tell apart composers with the same name.
        #[arg(long)]
        disambiguation: Option<String>,
        /// MusicBrainz id.
        #[arg(long)]
        mbid: Option<Mbid>,
    },
    /// Show a composer with their albums.
    Show { id: EntityId },
    /// Delete a composer. The albums stay.
    Delete { id: EntityId },
}

pub fn line(composer: &Composer) -> String {
    let note = composer.disambiguation.as_ref();
    let note = note.map_or_else(String::new, |note| format!(" ({note})"));
    format!("{}  {}{note}", composer.id, composer.name)
}

fn summary_line(summary: &ComposerSummary) -> String {
    format!(
        "{}  [{} albums]",
        line(&summary.composer),
        summary.album_count
    )
}

pub async fn run(
    command: ComposerCommand,
    sources: &ConfigSources,
    context: &Context,
) -> Result<()> {
    let app = App::open(sources.options().clone()).map_err(explain)?;
    match command {
        ComposerCommand::List => print_list(context, &app.list_composers().await?, summary_line),
        ComposerCommand::Add {
            name,
            sort_name,
            disambiguation,
            mbid,
        } => {
            let input = ComposerInput {
                name,
                sort_name,
                disambiguation,
                mbid,
            };
            let composer = app.create_composer(input).await?;
            context
                .output
                .emit(&composer, || format!("added composer {}", line(&composer)))
        }
        ComposerCommand::Show { id } => show(&app, id, context).await,
        ComposerCommand::Delete { id } => {
            app.delete_composer(id).await?;
            context
                .output
                .emit(&serde_json::json!({ "deleted": id }), || {
                    format!("deleted composer {id}")
                })
        }
    }
}

async fn show(app: &App, id: EntityId, context: &Context) -> Result<()> {
    let details = app.composer(id).await?;
    context.output.emit(&details, || {
        let composer = &details.composer;
        let header = fields(&[
            ("Id", Some(id.to_string())),
            ("Name", Some(composer.name.clone())),
            ("Sort name", composer.sort_name.clone()),
            ("Disambiguation", composer.disambiguation.clone()),
            ("MusicBrainz", composer.mbid.map(|mbid| mbid.to_string())),
        ]);
        with_children(header, "Albums", &details.albums, album::line)
    })
}
