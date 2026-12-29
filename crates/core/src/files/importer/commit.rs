//! Puts the files of one album into the library and a volume.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::entries::{Entry, Source, describe, planned_fields, save_entries};
use super::{AlbumGroup, ImportMode, ImportOptions, ProbedFile};
use crate::config::LocalVolumeConfig;
use crate::error::{DsotError, Result};
use crate::files::layout::LayoutFields;
use crate::files::local::{LocalStorage, join_rel, mtime_ms};
use crate::files::placing::{Slot, Staged, find_slot, prune_empty_folders};
use crate::files::scanner::relative_path;
use crate::files::tags::edit_tags;
use crate::files::{CanonicalTags, LocalCopy, ScanError, hash, naming};
use crate::model::{AudioAsset, EntityId, LocalFile, LocalFileSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatus {
    Copied,
    /// The volume has the same content already.
    AlreadyPresent,
    /// Would be copied.
    Planned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportedFile {
    pub from: PathBuf,
    /// Relative to the target volume.
    pub to: String,
    pub status: ImportStatus,
    /// Whether the original was deleted.
    pub source_removed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportedAlbum {
    pub source_dir: PathBuf,
    pub title: String,
    pub artist: Option<String>,
    /// Name of the catalog the release is from, if any.
    pub provider: Option<String>,
    /// Id of the release there.
    pub external_id: Option<String>,
    /// Confidence of an automatic match.
    pub score: Option<f32>,
    pub release_id: Option<EntityId>,
    pub files: Vec<ImportedFile>,
    /// Files that were not imported, or whose original could not be deleted.
    pub errors: Vec<ScanError>,
    #[serde(skip)]
    pub(super) recording_id: Option<EntityId>,
}

impl ImportedAlbum {
    /// What the album became: a release, or a single recording.
    pub(super) fn resolved_id(&self) -> Option<EntityId> {
        self.release_id.or(self.recording_id)
    }
}

/// The volume to import into.
#[derive(Clone)]
pub(super) struct Target {
    pub storage: LocalStorage,
    pub config: LocalVolumeConfig,
    /// Real path of the volume.
    pub root: PathBuf,
    /// Real path of the folder that is imported.
    pub source: PathBuf,
    pub options: ImportOptions,
}

impl Target {
    /// Import an album. Problems with single files do not stop the others.
    pub(super) fn commit(&self, group: AlbumGroup, source: Source) -> Result<ImportedAlbum> {
        let mut album = describe(&group, &source);
        if self.options.dry_run {
            for (index, file) in group.tracks.iter().enumerate() {
                let fields = planned_fields(&group, index, &source);
                let planned = self.plan_file(file, &fields)?;
                album.files.push(planned);
            }
            return Ok(album);
        }
        let store = self.storage.store();
        let entries = store.with(|store| save_entries(&mut store.library(), &group, &source))?;
        for (file, entry) in group.tracks.iter().zip(&entries) {
            match self.import_file(file, entry, &mut album.errors) {
                Ok(imported) => album.files.push(imported),
                Err(error @ (DsotError::Storage(_) | DsotError::StorePoisoned)) => {
                    return Err(error);
                }
                Err(error) => album.errors.push(problem(&file.path, error)),
            }
        }
        let first = entries.first();
        album.release_id = first.and_then(|e| Some(e.placement.as_ref()?.release.id));
        album.recording_id = first.map(|entry| entry.recording.id);
        Ok(album)
    }

    fn plan_file(&self, file: &ProbedFile, fields: &LayoutFields) -> Result<ImportedFile> {
        let planned = |to, status| ImportedFile {
            from: file.path.clone(),
            to,
            status,
            source_removed: false,
        };
        if let Some(copy) = self.find_copy(&file.asset.blake3)? {
            return Ok(planned(copy.file.rel_path, ImportStatus::AlreadyPresent));
        }
        let preferred = naming::render(&self.options.target_volume, &self.config, fields)?;
        Ok(
            match find_slot(&self.root, &preferred, &file.asset.blake3)? {
                Slot::Same(to) => planned(to, ImportStatus::AlreadyPresent),
                Slot::Free(to) => planned(to, ImportStatus::Planned),
            },
        )
    }

    /// A copy of some content that the volume has already.
    fn find_copy(&self, blake3: &str) -> Result<Option<LocalCopy>> {
        self.storage.store().with(|store| {
            let library = store.library();
            for file in library.local_files_by_blake3(blake3)? {
                if file.volume_name == self.options.target_volume
                    && let Some(copy) = self.storage.open(&library, file)?
                {
                    return Ok(Some(copy));
                }
            }
            Ok(None)
        })
    }

    fn import_file(
        &self,
        file: &ProbedFile,
        entry: &Entry,
        errors: &mut Vec<ScanError>,
    ) -> Result<ImportedFile> {
        let (asset, to, status) = match self.find_copy(&file.asset.blake3)? {
            Some(copy) => {
                let to = copy.file.rel_path;
                (file.asset.clone(), to, ImportStatus::AlreadyPresent)
            }
            None => self.copy_file(file, entry)?,
        };
        let path = join_rel(&self.root, &to);
        self.record(&asset, &to, &path, entry)?;
        let mut source_removed = false;
        if self.options.mode == ImportMode::Move {
            // Read the copy back before deleting the only other one.
            match hash::hash_file(&path)
                .and_then(|actual| hash::expect(&asset.blake3, actual))
                .and_then(|()| self.remove_source(file))
            {
                Ok(()) => source_removed = true,
                Err(error) => errors.push(problem(&file.path, error)),
            }
        }
        Ok(ImportedFile {
            from: file.path.clone(),
            to,
            status,
            source_removed,
        })
    }

    /// Copy a file to its place, with new tags if wanted. The returned asset
    /// describes the copy.
    fn copy_file(
        &self,
        file: &ProbedFile,
        entry: &Entry,
    ) -> Result<(AudioAsset, String, ImportStatus)> {
        let mut asset = file.asset.clone();
        let staged = Staged::copy(&self.root, &file.path, &asset.blake3)?;
        let (fields, tags) = self.storage.store().with(|store| {
            let library = store.library();
            let placement = entry.placement.as_ref();
            let fields = naming::fields(&library, &asset, &entry.recording, placement)?;
            let tags = CanonicalTags::from_catalog(&library, &entry.recording, placement)?;
            Ok((fields, tags))
        })?;
        if self.options.write_tags
            && let Some((blake3, byte_size)) =
                edit_tags(staged.path(), &file.path, &asset.blake3, &tags)?
        {
            asset = AudioAsset {
                blake3,
                byte_size,
                ..asset
            };
        }
        let preferred = naming::render(&self.options.target_volume, &self.config, &fields)?;
        Ok(match find_slot(&self.root, &preferred, &asset.blake3)? {
            Slot::Same(to) => (asset, to, ImportStatus::AlreadyPresent),
            Slot::Free(to) => {
                staged.place(&to)?;
                (asset, to, ImportStatus::Copied)
            }
        })
    }

    fn record(&self, asset: &AudioAsset, rel_path: &str, path: &Path, entry: &Entry) -> Result<()> {
        let metadata = fs::metadata(path).map_err(DsotError::io(path))?;
        self.storage.store().with(|store| {
            let mut library = store.library();
            let known = library.find_asset_by_blake3(&asset.blake3)?;
            library.put(&AudioAsset {
                recording_id: Some(entry.recording.id),
                ..known.unwrap_or_else(|| asset.clone())
            })?;
            library.upsert_local_file(&LocalFile {
                volume_name: self.options.target_volume.clone(),
                rel_path: rel_path.to_string(),
                blake3: asset.blake3.clone(),
                source: LocalFileSource::Volume,
                mtime_ms: mtime_ms(&metadata),
                byte_size: metadata.len(),
                last_accessed_ms: library.now_ms(),
            })?;
            let storage = &self.storage;
            storage.update_advertisement(&mut library, &asset.blake3)
        })
    }

    /// Delete an imported file, also from the index if it was in a volume.
    fn remove_source(&self, file: &ProbedFile) -> Result<()> {
        let path = &file.path;
        // It may have been replaced since it was copied.
        hash::expect(&file.asset.blake3, hash::hash_file(path)?)?;
        fs::remove_file(path).map_err(DsotError::io(path))?;
        prune_empty_folders(&self.source, path);
        self.storage.store().with(|store| {
            let mut library = store.library();
            for (name, volume) in &self.storage.config().local {
                let root = fs::canonicalize(&volume.path).ok();
                let Some(rel_path) = root.and_then(|root| relative_path(&root, path)) else {
                    continue;
                };
                if let Some(file) = library.local_file(name, &rel_path)? {
                    library.remove_local_file(name, &rel_path)?;
                    self.storage
                        .update_advertisement(&mut library, &file.blake3)?;
                }
            }
            Ok(())
        })
    }
}

fn problem(path: &Path, error: impl ToString) -> ScanError {
    ScanError {
        path: path.display().to_string(),
        error: error.to_string(),
    }
}
