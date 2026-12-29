use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Args;
use dsot_core::catalog::{CatalogProvider, MusicBrainzCatalogProvider};
use dsot_core::config::DEFAULT_VOLUME;
use dsot_core::files::importer::{
    DEFAULT_MIN_CONFIDENCE, ImportMode, ImportOptions, ImportReport, ImportStatus, ImportedAlbum,
    InboxRoutedAlbum, import_directory,
};
use dsot_core::model::Mbid;
use dsot_core::musicbrainz::LiveProvider;

use super::FileSession;
use crate::context::Context;

#[derive(Debug, Args)]
pub struct ImportArgs {
    /// Folder with audio files, of one or many albums.
    dir: PathBuf,
    /// Managed volume to import into.
    #[arg(long, value_name = "VOLUME", default_value = DEFAULT_VOLUME)]
    to: String,
    /// Delete the original files after they were imported.
    #[arg(long = "move")]
    move_files: bool,
    /// Write the tags of the release into the imported copies.
    #[arg(long)]
    write_tags: bool,
    /// Only show what would be imported.
    #[arg(long)]
    dry_run: bool,
    /// Trust the tags of the files and do not ask MusicBrainz.
    #[arg(long, conflicts_with_all = ["mbid", "min_confidence"])]
    as_is: bool,
    /// Import all files as this MusicBrainz release.
    #[arg(long, value_name = "RELEASE", conflicts_with = "min_confidence")]
    mbid: Option<Mbid>,
    /// How sure an automatic match must be, from 0 to 1.
    #[arg(long, value_name = "FLOAT", default_value_t = DEFAULT_MIN_CONFIDENCE, value_parser = confidence)]
    min_confidence: f32,
}

fn confidence(text: &str) -> std::result::Result<f32, String> {
    let value: f32 = text.parse().map_err(|_| "not a number".to_string())?;
    if (0.0..=1.0).contains(&value) {
        return Ok(value);
    }
    Err("must be from 0 to 1".to_string())
}

pub async fn run(args: &ImportArgs, context: &Context, session: &FileSession) -> Result<()> {
    let options = ImportOptions {
        target_volume: args.to.clone(),
        mode: if args.move_files {
            ImportMode::Move
        } else {
            ImportMode::Copy
        },
        write_tags: args.write_tags,
        dry_run: args.dry_run,
        as_is: args.as_is,
        explicit_release_id: args.mbid.map(|mbid| mbid.to_string()),
        min_confidence: args.min_confidence,
    };
    let provider = if args.as_is {
        None
    } else {
        let live = LiveProvider::new(&context.config.musicbrainz)?;
        Some(MusicBrainzCatalogProvider::new(live))
    };
    let provider = provider.as_ref().map(|p| p as &dyn CatalogProvider);
    let report = import_directory(&session.storage, &args.dir, provider, &options).await?;
    context.output.emit(&report, || describe(&report))?;
    let failed: usize = report.imported.iter().map(|album| album.errors.len()).sum();
    if failed > 0 {
        bail!("{failed} file(s) failed");
    }
    Ok(())
}

fn describe(report: &ImportReport) -> String {
    let mut lines = Vec::new();
    for album in &report.imported {
        describe_import(album, report, &mut lines);
    }
    for album in &report.inbox {
        describe_inbox(album, &mut lines);
    }
    for error in &report.errors {
        lines.push(format!("cannot read {}: {}", error.path, error.error));
    }
    if lines.is_empty() {
        lines.push("no audio files found".to_string());
    }
    lines.join("\n")
}

fn describe_import(album: &ImportedAlbum, report: &ImportReport, lines: &mut Vec<String>) {
    let verb = if report.dry_run {
        "would import"
    } else {
        "imported"
    };
    let artist = album.artist.as_deref().unwrap_or("unknown artist");
    let how = match (&album.external_id, album.score) {
        (_, Some(score)) => format!("match {score:.2}"),
        (Some(_), None) => "chosen release".to_string(),
        (None, None) => "as-is".to_string(),
    };
    lines.push(format!(
        "{verb} {artist} - {} ({how}): {} files to {}",
        album.title,
        album.files.len(),
        report.target_volume
    ));
    for file in &album.files {
        let note = match file.status {
            ImportStatus::AlreadyPresent => " (already there)",
            ImportStatus::Copied | ImportStatus::Planned => "",
        };
        lines.push(format!("  {}{note}", file.to));
    }
    for error in &album.errors {
        lines.push(format!("  failed {}: {}", error.path, error.error));
    }
}

fn describe_inbox(album: &InboxRoutedAlbum, lines: &mut Vec<String>) {
    let dir = album.source_dir.display();
    lines.push(format!(
        "not imported: {} ({} files) in {dir}: {}",
        album.album, album.track_count, album.reason
    ));
    for candidate in &album.suggestions {
        let date = candidate.release_date.as_deref().unwrap_or("no date");
        lines.push(format!(
            "  {:.2}  {} - {} ({date}, {} tracks)",
            candidate.score, candidate.artist, candidate.title, candidate.track_count
        ));
        let id = &candidate.external_id;
        lines.push(format!(
            "        dsot file import {} --mbid {id}",
            quoted(album)
        ));
    }
    if album.suggestions.is_empty() {
        let dir = quoted(album);
        lines.push(format!(
            "  to trust its tags: dsot file import {dir} --as-is"
        ));
    }
}

/// The folder as an argument for a shell.
fn quoted(album: &InboxRoutedAlbum) -> String {
    let dir = album.source_dir.display().to_string();
    format!("'{}'", dir.replace('\'', r"'\''"))
}
