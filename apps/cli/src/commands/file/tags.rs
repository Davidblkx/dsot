use anyhow::{Result, bail};
use clap::Args;
use dsot_core::files::{
    TagWriteOptions, TagWriteSummary, write_asset_tags, write_release_tags, write_volume_tags,
};
use dsot_core::model::EntityId;

use super::FileSession;
use crate::context::Context;

#[derive(Debug, Args)]
#[command(group = clap::ArgGroup::new("target").required(true))]
pub struct WriteTagsArgs {
    /// Asset whose local file gets the tags.
    #[arg(group = "target")]
    asset: Option<EntityId>,
    /// All local files of a release.
    #[arg(long, value_name = "ID", group = "target")]
    release: Option<EntityId>,
    /// All files of a managed volume.
    #[arg(long, value_name = "VOLUME", group = "target")]
    volume: Option<String>,
    /// Also change files that a cloud storage with `no_metadata` has, too.
    /// Its copies then hold an older version. Volumes with `no_metadata` stay
    /// protected.
    #[arg(long)]
    force: bool,
}

pub fn run(args: &WriteTagsArgs, context: &Context, session: &FileSession) -> Result<()> {
    let storage = &session.storage;
    let summary = if let Some(volume) = &args.volume {
        write_volume_tags(storage, volume, args.force)?
    } else if let Some(release) = args.release {
        write_release_tags(storage, release, args.force)?
    } else if let Some(asset) = args.asset {
        let options = TagWriteOptions {
            force: args.force,
            ..Default::default()
        };
        let mut summary = TagWriteSummary::default();
        summary.add(asset, Ok(write_asset_tags(storage, asset, &options)?))?;
        summary
    } else {
        bail!("name an asset, a release or a volume");
    };
    context.output.emit(&summary, || describe(&summary))?;
    if !summary.errors.is_empty() {
        bail!("{} file(s) failed", summary.errors.len());
    }
    Ok(())
}

fn describe(summary: &TagWriteSummary) -> String {
    let mut lines = vec![format!(
        "{} updated, {} unchanged",
        summary.updated, summary.unchanged
    )];
    if summary.skipped_no_metadata > 0 {
        lines.push(format!(
            "{} skipped because a storage with no_metadata has them; --force changes them anyway",
            summary.skipped_no_metadata
        ));
    }
    if summary.skipped_not_local > 0 {
        lines.push(format!(
            "{} skipped without a file in a writable volume of this device",
            summary.skipped_not_local
        ));
    }
    if summary.skipped_unidentified > 0 {
        lines.push(format!(
            "{} skipped because they are not linked to a recording",
            summary.skipped_unidentified
        ));
    }
    for error in &summary.errors {
        lines.push(format!("failed {}: {}", error.item, error.reason));
    }
    lines.join("\n")
}
