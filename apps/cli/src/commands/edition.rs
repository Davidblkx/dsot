//! `dsot release create-edition`.

use anyhow::Result;
use clap::Args;
use dsot_core::app::{
    App, CreateVirtualEditionRequest, MatchConfidence, ReleaseDetails, TrackMatchSuggestion,
    VirtualEditionPreview, VirtualTrackInput,
};
use dsot_core::catalog::parse_release_ref;
use dsot_core::model::EntityId;
use serde::Serialize;

use super::release::line;
use crate::context::{ConfigSources, Context, explain};

#[derive(Debug, Args)]
pub struct CreateEditionArgs {
    /// The release that has the files.
    #[arg(value_name = "SOURCE_RELEASE_ID")]
    source: EntityId,
    /// The edition to create, such as deezer:302127.
    #[arg(long, value_name = "PROVIDER:ID")]
    from: String,
    /// Open this edition for the album from now on.
    #[arg(long)]
    set_default: bool,
}

#[derive(Serialize)]
struct CreatedEdition {
    #[serde(flatten)]
    release: ReleaseDetails,
    /// How each track was matched.
    matches: Vec<TrackMatchSuggestion>,
}

pub async fn create(
    args: CreateEditionArgs,
    sources: &ConfigSources,
    context: &Context,
) -> Result<()> {
    let app = App::open(sources.options().clone()).map_err(explain)?;
    let (provider, id) = parse_release_ref(&args.from)?;
    let preview = app.preview_virtual_edition(args.source, &provider, &id);
    let preview = preview.await?;
    let request = accept(&preview, args.set_default);
    let created = CreatedEdition {
        release: app.create_virtual_edition(args.source, request).await?,
        matches: preview.matches,
    };
    context.output.emit(&created, || describe(&created))
}

/// Take the suggested recordings as they are.
fn accept(preview: &VirtualEditionPreview, set_as_default: bool) -> CreateVirtualEditionRequest {
    let release = &preview.catalog_release;
    let tracks = preview.matches.iter().map(|found| {
        let track = &found.catalog_track;
        VirtualTrackInput {
            disc_number: track.disc_number,
            position: track.position,
            title: track.title.clone(),
            recording_id: found.suggested_recording_id,
            duration_ms: track.recording.duration_ms,
        }
    });
    CreateVirtualEditionRequest {
        title: release.title.clone(),
        release_date: release.release_date.clone(),
        country: release.country.clone(),
        format: release.format.clone(),
        label: release.label.clone(),
        barcode: release.barcode.clone(),
        mbid: release.mbid,
        provider: Some(preview.provider.clone()),
        external_id: Some(release.external_id.clone()),
        tracks: tracks.collect(),
        set_as_default,
    }
}

fn describe(created: &CreatedEdition) -> String {
    let mut lines = vec![format!(
        "created edition {}",
        line(&created.release.release)
    )];
    let mut missing = 0;
    for found in &created.matches {
        let track = &found.catalog_track;
        let state = match found.confidence {
            MatchConfidence::Exact => "exact",
            MatchConfidence::Likely => "likely",
            MatchConfidence::Unmatched => "no file",
        };
        missing += usize::from(found.suggested_recording_id.is_none());
        lines.push(format!(
            "  {}-{:02} {}  [{state}]",
            track.disc_number, track.position, track.title
        ));
    }
    let count = created.matches.len();
    lines.push(format!(
        "{} of {count} tracks have a recording",
        count - missing
    ));
    lines.join("\n")
}
