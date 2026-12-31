//! Tags the local copy of an asset and moves the asset on to its new hash.

use std::fs;

use serde::Serialize;

use super::record::record;
use super::{CanonicalTags, write_verified};
use crate::config::LocalVolumeConfig;
use crate::error::{DsotError, Result};
use crate::files::backend::require_managed;
use crate::files::health::{StorageHealth, check_volume};
use crate::files::local::{LocalCopy, LocalStorage, mtime_ms};
use crate::files::{AssetProblem, naming};
use crate::model::{AudioAsset, BackendKind, EntityId, LocalFile, LocalFileSource, Release};
use crate::progress::Progress;
use crate::storage::LibraryService;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagWriteOptions {
    /// Volume with the file to change; otherwise the best managed one.
    pub target_volume: Option<String>,
    /// Release to take album tags from, for a recording on several.
    pub release: Option<EntityId>,
    /// Also change assets with a copy on a cloud storage that has
    /// `no_metadata` set. That copy then holds an older version.
    pub force: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TagWriteStatus {
    Updated,
    /// The file has these tags already.
    Unchanged,
    /// Protected by the `no_metadata` option of a cloud storage.
    SkippedNoMetadata,
    /// No file on this device to change.
    SkippedNotLocal,
    /// Not linked to a recording, so there is nothing to write.
    SkippedUnidentified,
}

/// What happened to one asset. The file is set if it has the right tags now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TagWriteReport {
    pub asset_id: EntityId,
    pub status: TagWriteStatus,
    pub volume: Option<String>,
    pub rel_path: Option<String>,
    /// Content of the asset from now on.
    pub blake3: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TagWriteSummary {
    pub updated: usize,
    pub unchanged: usize,
    pub skipped_no_metadata: usize,
    pub skipped_not_local: usize,
    pub skipped_unidentified: usize,
    pub errors: Vec<AssetProblem>,
}

impl TagWriteSummary {
    /// Count an outcome. Fails on problems that are not about one file.
    pub fn add(&mut self, id: EntityId, result: Result<TagWriteReport>) -> Result<()> {
        let count = match result {
            Ok(report) => match report.status {
                TagWriteStatus::Updated => &mut self.updated,
                TagWriteStatus::Unchanged => &mut self.unchanged,
                TagWriteStatus::SkippedNoMetadata => &mut self.skipped_no_metadata,
                TagWriteStatus::SkippedNotLocal => &mut self.skipped_not_local,
                TagWriteStatus::SkippedUnidentified => &mut self.skipped_unidentified,
            },
            Err(error @ (DsotError::Storage(_) | DsotError::StorePoisoned)) => return Err(error),
            Err(error) => {
                self.errors.push(AssetProblem {
                    item: id.to_string(),
                    reason: error.to_string(),
                });
                return Ok(());
            }
        };
        *count += 1;
        Ok(())
    }
}

/// Write the tags of every file of a volume.
pub fn write_volume_tags(
    storage: &LocalStorage,
    volume: &str,
    force: bool,
) -> Result<TagWriteSummary> {
    write_volume_tags_watched(storage, volume, force, &Progress::default())
}

/// Like [`write_volume_tags`]. Counts files, and stops in between.
pub fn write_volume_tags_watched(
    storage: &LocalStorage,
    volume: &str,
    force: bool,
    progress: &Progress,
) -> Result<TagWriteSummary> {
    let assets = storage.store().with(|store| {
        let library = store.library();
        let config = storage.volume(volume)?;
        require_taggable(volume, config)?;
        StorageHealth::from(check_volume(&library, volume, config)?).require(volume)?;
        let mut assets = Vec::new();
        for file in library.local_files_in_volume(volume)? {
            assets.extend(library.find_asset_by_blake3(&file.blake3)?);
        }
        Ok(assets)
    })?;
    let options = TagWriteOptions {
        target_volume: Some(volume.to_string()),
        release: None,
        force,
    };
    progress.add_total(assets.len());
    write_all(storage, &assets, &options, progress)
}

/// Write the tags of the local files of a release.
pub fn write_release_tags(
    storage: &LocalStorage,
    release: EntityId,
    force: bool,
) -> Result<TagWriteSummary> {
    let store = storage.store();
    let assets = store.with(|store| store.library().assets_of_release(release))?;
    let options = TagWriteOptions {
        target_volume: None,
        release: Some(release),
        force,
    };
    write_all(storage, &assets, &options, &Progress::default())
}

fn write_all(
    storage: &LocalStorage,
    assets: &[AudioAsset],
    options: &TagWriteOptions,
    progress: &Progress,
) -> Result<TagWriteSummary> {
    let mut summary = TagWriteSummary::default();
    let mut done = std::collections::HashSet::new();
    for asset in assets {
        if progress.is_cancelled() {
            break;
        }
        if done.insert(&asset.blake3) {
            summary.add(asset.id, write_asset_tags(storage, asset.id, options))?;
        }
        progress.advance();
    }
    Ok(summary)
}

/// Write the tags of one local copy of an asset. The asset keeps its id and
/// gets the new hash; copies elsewhere keep the old content.
pub fn write_asset_tags(
    storage: &LocalStorage,
    asset_id: EntityId,
    options: &TagWriteOptions,
) -> Result<TagWriteReport> {
    let (asset, prepared) = storage.store().with(|store| {
        let library = store.library();
        let asset: AudioAsset = library.require(asset_id)?;
        let prepared = prepare(storage, &library, &asset, options)?;
        Ok((asset, prepared))
    })?;
    let report = |status, blake3: &str, file: Option<&LocalFile>| TagWriteReport {
        asset_id,
        status,
        volume: file.map(|file| file.volume_name.clone()),
        rel_path: file.map(|file| file.rel_path.clone()),
        blake3: blake3.to_string(),
    };
    let (copy, tags) = match prepared {
        Ok(prepared) => prepared,
        Err(status) => return Ok(report(status, &asset.blake3, None)),
    };
    let metadata = fs::metadata(&copy.path).map_err(DsotError::io(&copy.path))?;
    if mtime_ms(&metadata) != copy.file.mtime_ms {
        return Err(DsotError::TagWrite {
            path: copy.path,
            message: "the file changed since the last scan; scan the volume first".to_string(),
        });
    }
    // Copying can take long, so it happens without holding the store.
    let Some((blake3, byte_size)) = write_verified(&copy.path, &asset.blake3, &tags)? else {
        let status = TagWriteStatus::Unchanged;
        return Ok(report(status, &asset.blake3, Some(&copy.file)));
    };
    let metadata = fs::metadata(&copy.path).map_err(DsotError::io(&copy.path))?;
    let file = LocalFile {
        blake3: blake3.clone(),
        mtime_ms: mtime_ms(&metadata),
        byte_size,
        ..copy.file
    };
    let store = storage.store();
    store.with(|store| record(storage, &mut store.library(), &asset.blake3, &file))?;
    Ok(report(TagWriteStatus::Updated, &blake3, Some(&file)))
}

fn require_taggable(name: &str, config: &LocalVolumeConfig) -> Result<()> {
    require_managed(name, config.mode)?;
    if config.no_metadata {
        return Err(DsotError::StorageNoMetadata(name.to_string()));
    }
    Ok(())
}

type Prepared = std::result::Result<(LocalCopy, CanonicalTags), TagWriteStatus>;

/// Choose the file to change and what to write, or say why not.
fn prepare(
    storage: &LocalStorage,
    library: &LibraryService<'_>,
    asset: &AudioAsset,
    options: &TagWriteOptions,
) -> Result<Prepared> {
    if let Some(name) = &options.target_volume {
        require_taggable(name, storage.volume(name)?)?;
    }
    let Some(copy) = choose_copy(storage, library, asset, options)? else {
        return Ok(Err(TagWriteStatus::SkippedNotLocal));
    };
    let Some(recording) = naming::recording_of(library, asset)? else {
        return Ok(Err(TagWriteStatus::SkippedUnidentified));
    };
    if !options.force && is_protected(storage, library, asset)? {
        return Ok(Err(TagWriteStatus::SkippedNoMetadata));
    }
    let placement = match options.release {
        Some(id) => {
            library.require::<Release>(id)?;
            let mut placements = library.placements_of(recording.id)?.into_iter();
            placements.find(|placement| placement.release.id == id)
        }
        None => naming::placement_of_file(library, &copy.file, &recording)?,
    };
    let tags = CanonicalTags::from_catalog(library, &recording, placement.as_ref())?;
    Ok(Ok((copy, tags)))
}

/// The best copy that may be changed. Fails if there are only others.
fn choose_copy(
    storage: &LocalStorage,
    library: &LibraryService<'_>,
    asset: &AudioAsset,
    options: &TagWriteOptions,
) -> Result<Option<LocalCopy>> {
    let mut refusal = None;
    for (_, file) in storage.candidates(library, &asset.blake3)? {
        let name = file.volume_name.clone();
        let is_other = options.target_volume.as_ref().is_some_and(|t| *t != name);
        if file.source == LocalFileSource::Cache || is_other {
            continue;
        }
        let problem = match require_taggable(&name, storage.volume(&name)?) {
            Ok(()) => match storage.open(library, file)? {
                Some(copy) => return Ok(Some(copy)),
                None => DsotError::StorageUnavailable {
                    name,
                    reason: "the file or its volume is not there".to_string(),
                },
            },
            Err(error) => error,
        };
        refusal.get_or_insert(problem);
    }
    refusal.map_or(Ok(None), Err)
}

/// Whether a cloud storage wants its copy of the asset to stay current. One
/// that is not configured on this device may well want that.
fn is_protected(
    storage: &LocalStorage,
    library: &LibraryService<'_>,
    asset: &AudioAsset,
) -> Result<bool> {
    let locations = library.locations_by_blake3(&asset.blake3)?;
    Ok(locations
        .iter()
        .any(|location| match location.backend_kind {
            BackendKind::Peer => false,
            BackendKind::S3 => {
                let config = storage.config().s3.get(&location.backend_ref);
                config.is_none_or(|config| config.no_metadata)
            }
            _ => true,
        }))
}
