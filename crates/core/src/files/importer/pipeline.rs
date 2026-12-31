//! Imports a folder: what goes into the library and what into the inbox.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::commit::{ImportedAlbum, Target};
use super::entries::Source;
use super::group::group_directory_without;
use super::named::named_release;
use super::target::{check_source, prepare_target};
use super::{
    AlbumGroup, DEFAULT_MIN_CONFIDENCE, MatchDecision, ScoredCandidate, inbox,
    match_album_group_in_chain,
};
use crate::catalog::{CatalogProvider, ProviderChain};
use crate::config::DEFAULT_VOLUME;
use crate::error::{DsotError, Result};
use crate::files::ScanError;
use crate::files::local::LocalStorage;
use crate::files::volume::blocking;
use crate::progress::Progress;

/// Releases suggested for an album in the inbox, and how many of them can be
/// from the same catalog.
const MAX_SUGGESTIONS: usize = 6;
const MAX_PER_CATALOG: usize = 3;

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
    /// Only ask the catalog with this name.
    pub provider: Option<String>,
    /// Import everything as this release, like `deezer:302127`. The name of
    /// the catalog can be left out for MBIDs, and if `provider` is set.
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
            provider: None,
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
    /// Ended early, because it was cancelled.
    pub stopped: bool,
}

/// Import every album below `source_dir` into a managed volume. Without any
/// catalogs, the tags of the files are used.
pub async fn import_directory(
    storage: &LocalStorage,
    source_dir: &Path,
    catalogs: Option<&ProviderChain>,
    options: &ImportOptions,
) -> Result<ImportReport> {
    import_directory_watched(storage, source_dir, catalogs, options, &Progress::default()).await
}

/// Like [`import_directory`]. Counts albums, and stops in between.
pub async fn import_directory_watched(
    storage: &LocalStorage,
    source_dir: &Path,
    catalogs: Option<&ProviderChain>,
    options: &ImportOptions,
    progress: &Progress,
) -> Result<ImportReport> {
    let target = prepare_target(storage, source_dir, options)?;
    check_source(&target)?;
    let catalogs = Catalogs::select(catalogs, options)?;
    let (source, skipped) = (target.source.clone(), target.root.clone());
    let found = blocking(move || Ok(group_directory_without(&source, Some(&skipped)))).await?;
    let mut report = ImportReport {
        target_volume: options.target_volume.clone(),
        dry_run: options.dry_run,
        errors: found.errors,
        ..Default::default()
    };
    progress.set_total(found.groups.len());
    if let Catalogs::Release(provider, id) = &catalogs {
        progress.set_total(1);
        let (group, origins, source) =
            named_release(&target.source, found.groups, *provider, id).await?;
        let album = commit(&target, group, origins, source).await?;
        report.imported.push(album);
        progress.advance();
        return Ok(report);
    }
    for group in found.groups {
        progress.set_detail(&group.album_hint);
        let source = tokio::select! {
            biased;
            () = progress.cancelled() => {
                report.stopped = true;
                break;
            }
            source = choose_source(&group, &catalogs, options.min_confidence) => source,
        };
        match source {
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
        progress.advance();
    }
    progress.set_detail(format!(
        "{} imported, {} in the inbox",
        report.imported.len(),
        report.inbox.len()
    ));
    Ok(report)
}

/// Where to look for releases.
enum Catalogs<'a> {
    Tags,
    Chain(Cow<'a, ProviderChain>),
    /// Only this one release.
    Release(&'a dyn CatalogProvider, String),
}

impl<'a> Catalogs<'a> {
    fn select(chain: Option<&'a ProviderChain>, options: &ImportOptions) -> Result<Self> {
        let provider = options.provider.as_deref();
        let Some(chain) = chain.filter(|_| !options.as_is) else {
            if options.explicit_release_id.is_some() || provider.is_some() {
                let message = "a release or catalog can only be named when catalogs are used";
                return Err(DsotError::Import(message.to_string()));
            }
            return Ok(Self::Tags);
        };
        if let Some(reference) = &options.explicit_release_id {
            let (provider, id) = chain.resolve(provider, reference)?;
            return Ok(Self::Release(provider, id));
        }
        let chain = match provider {
            Some(name) => Cow::Owned(chain.only(name)?),
            None => Cow::Borrowed(chain),
        };
        if chain.providers().next().is_none() {
            let message = "no catalog is available; see `catalog.providers` in the configuration";
            return Err(DsotError::Import(message.to_string()));
        }
        Ok(Self::Chain(chain))
    }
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

/// Find out what an album is, without changing anything.
async fn choose_source(
    group: &AlbumGroup,
    catalogs: &Catalogs<'_>,
    min_confidence: f32,
) -> std::result::Result<Source, InboxRoutedAlbum> {
    let Catalogs::Chain(chain) = catalogs else {
        return Ok(Source::Tags);
    };
    let decision = match_album_group_in_chain(group, chain, min_confidence).await;
    route(group, decision, min_confidence)
}

/// Turn a decision into an import, or into the reason why there is none.
fn route(
    group: &AlbumGroup,
    decision: MatchDecision,
    min_confidence: f32,
) -> std::result::Result<Source, InboxRoutedAlbum> {
    let (reason, mut suggestions) = match decision {
        MatchDecision::Matched {
            provider,
            release,
            score,
            track_map,
        } => {
            return Ok(Source::Release {
                provider,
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
    let mut counts: HashMap<String, usize> = HashMap::new();
    suggestions.retain(|candidate| {
        let count = counts.entry(candidate.provider.clone()).or_default();
        *count += 1;
        *count <= MAX_PER_CATALOG
    });
    suggestions.truncate(MAX_SUGGESTIONS);
    Err(InboxRoutedAlbum {
        source_dir: group.source_dir.clone(),
        album: group.album_hint.clone(),
        track_count: group.tracks.len(),
        reason,
        suggestions,
    })
}
