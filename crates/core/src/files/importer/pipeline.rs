//! Imports a folder: what goes into the library and what into the inbox.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::commit::{ImportedAlbum, Target};
use super::entries::Source;
use super::group::group_directory_without;
use super::named::named_release;
use super::{
    AlbumGroup, DEFAULT_MIN_CONFIDENCE, MatchDecision, ScoredCandidate, inbox, match_album_group,
};
use crate::catalog::CatalogProvider;
use crate::config::{DEFAULT_VOLUME, StorageMode};
use crate::error::{DsotError, Result};
use crate::files::ScanError;
use crate::files::backend::require_managed;
use crate::files::health::{StorageHealth, check_volume};
use crate::files::local::LocalStorage;
use crate::files::marker::ensure_marker;
use crate::files::volume::blocking;

/// Release ids suggested for an album in the inbox.
const MAX_SUGGESTIONS: usize = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportMode {
    #[default]
    Copy,
    /// Delete each file once its copy is safe and recorded.
    Move,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportOptions {
    /// Managed volume that gets the files.
    pub target_volume: String,
    pub mode: ImportMode,
    /// Write what the catalog knows into the copies.
    pub write_tags: bool,
    /// Only report what would happen. The catalog is still asked.
    pub dry_run: bool,
    /// Trust the tags of the files instead of looking for a release.
    pub as_is: bool,
    /// Import everything as this release of the provider.
    pub explicit_release_id: Option<String>,
    pub min_confidence: f32,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            target_volume: DEFAULT_VOLUME.to_string(),
            mode: ImportMode::Copy,
            write_tags: false,
            dry_run: false,
            as_is: false,
            explicit_release_id: None,
            min_confidence: DEFAULT_MIN_CONFIDENCE,
        }
    }
}

/// An album that was left alone, to be decided on by the user.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InboxRoutedAlbum {
    pub source_dir: PathBuf,
    pub album: String,
    pub track_count: usize,
    pub reason: String,
    /// Best first.
    pub suggestions: Vec<ScoredCandidate>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ImportReport {
    pub target_volume: String,
    pub dry_run: bool,
    pub imported: Vec<ImportedAlbum>,
    pub inbox: Vec<InboxRoutedAlbum>,
    /// Files that could not be read at all.
    pub errors: Vec<ScanError>,
}

/// Import every album below `source_dir` into a managed volume. Without a
/// provider, the tags of the files are used.
pub async fn import_directory(
    storage: &LocalStorage,
    source_dir: &Path,
    provider: Option<&dyn CatalogProvider>,
    options: &ImportOptions,
) -> Result<ImportReport> {
    let target = prepare_target(storage, source_dir, options)?;
    check_source(&target)?;
    let (source, skipped) = (target.source.clone(), target.root.clone());
    let found = blocking(move || Ok(group_directory_without(&source, Some(&skipped)))).await?;
    let mut report = ImportReport {
        target_volume: options.target_volume.clone(),
        dry_run: options.dry_run,
        errors: found.errors,
        ..Default::default()
    };
    if let Some(id) = &options.explicit_release_id {
        let provider = provider.filter(|_| !options.as_is).ok_or_else(|| {
            DsotError::Import("a release can only be named when a catalog is used".to_string())
        })?;
        let (group, origins, source) =
            named_release(&target.source, found.groups, provider, id).await?;
        let album = commit(&target, group, origins, source).await?;
        report.imported.push(album);
        return Ok(report);
    }
    for group in found.groups {
        let decision = match provider.filter(|_| !options.as_is) {
            Some(provider) => match_album_group(&group, provider, options.min_confidence).await,
            None => {
                let origins = vec![inbox::reference(&group)];
                let album = commit(&target, group, origins, Source::Tags).await?;
                report.imported.push(album);
                continue;
            }
        };
        match route(&group, decision, options.min_confidence) {
            Ok(source) => {
                let origins = vec![inbox::reference(&group)];
                let album = commit(&target, group, origins, source).await?;
                report.imported.push(album);
            }
            Err(routed) => {
                if !options.dry_run {
                    inbox::queue(storage, &group, &routed)?;
                }
                report.inbox.push(routed);
            }
        }
    }
    Ok(report)
}

async fn commit(
    target: &Target,
    group: AlbumGroup,
    origins: Vec<String>,
    source: Source,
) -> Result<ImportedAlbum> {
    let target = target.clone();
    blocking(move || {
        let album = target.commit(group, source)?;
        if !target.options.dry_run && album.errors.is_empty() {
            inbox::resolve(&target.storage, &origins, album.resolved_id())?;
        }
        Ok(album)
    })
    .await
}

fn prepare_target(
    storage: &LocalStorage,
    source_dir: &Path,
    options: &ImportOptions,
) -> Result<Target> {
    let name = &options.target_volume;
    let config = storage.volume(name)?;
    require_managed(name, config.mode)?;
    if options.write_tags && config.no_metadata {
        return Err(DsotError::StorageNoMetadata(name.clone()));
    }
    storage.store().with(|store| {
        let mut library = store.library();
        StorageHealth::from(check_volume(&library, name, config)?).require(name)?;
        if options.dry_run {
            return Ok(());
        }
        ensure_marker(&mut library, name, &config.path)
    })?;
    Ok(Target {
        storage: storage.clone(),
        root: canonical(&config.path)?,
        source: canonical(source_dir)?,
        config: config.clone(),
        options: options.clone(),
    })
}

fn canonical(path: &Path) -> Result<PathBuf> {
    std::fs::canonicalize(path).map_err(DsotError::io(path))
}

/// Whether it is fine to import from the source.
fn check_source(target: &Target) -> Result<()> {
    let (source, options) = (&target.source, &target.options);
    if !source.is_dir() {
        let message = format!("{} is not a folder", source.display());
        return Err(DsotError::Import(message));
    }
    if source.starts_with(&target.root) {
        return Err(DsotError::Import(format!(
            "{} is in volume \"{}\" already; scan and organize that instead",
            source.display(),
            options.target_volume
        )));
    }
    if options.mode == ImportMode::Move {
        for (name, volume) in &target.storage.config().local {
            let Ok(root) = canonical(&volume.path) else {
                continue; // not mounted
            };
            let overlaps = source.starts_with(&root) || root.starts_with(source);
            if volume.mode == StorageMode::ReadOnly && overlaps {
                return Err(DsotError::StorageReadOnly(name.clone()));
            }
        }
    }
    Ok(())
}

/// Turn a decision into an import, or into the reason why there is none.
fn route(
    group: &AlbumGroup,
    decision: MatchDecision,
    min_confidence: f32,
) -> std::result::Result<Source, InboxRoutedAlbum> {
    let (reason, mut suggestions) = match decision {
        MatchDecision::Matched {
            release,
            score,
            track_map,
        } => {
            return Ok(Source::Release {
                release,
                score: Some(score),
                track_map,
            });
        }
        MatchDecision::Ambiguous { candidates } => {
            let near = candidates.first().map_or(0.0, |best| best.score);
            let reason = format!("several releases fit equally well (best {near:.2})");
            (reason, candidates)
        }
        MatchDecision::Unmatched { candidates } => {
            let reason = match candidates.first() {
                None => "no release found".to_string(),
                Some(best) if best.score < min_confidence => {
                    format!("no confident match (best {:.2})", best.score)
                }
                Some(_) => "some files are not on the best release".to_string(),
            };
            (reason, candidates)
        }
        MatchDecision::ProviderError(error) => (format!("lookup failed: {error}"), Vec::new()),
    };
    suggestions.truncate(MAX_SUGGESTIONS);
    Err(InboxRoutedAlbum {
        source_dir: group.source_dir.clone(),
        album: group.album_hint.clone(),
        track_count: group.tracks.len(),
        reason,
        suggestions,
    })
}
