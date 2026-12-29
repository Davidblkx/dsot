//! Indexes the audio files of local volumes. Never modifies them.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::Serialize;
use walkdir::{DirEntry, WalkDir};

use super::health::{VolumeState, check_volume};
use super::local::{self, LocalStorage};
use super::marker::ensure_marker;
use super::matcher;
use super::probe::AudioProbe;
use crate::config::{LocalVolumeConfig, StorageMode};
use crate::error::{DsotError, Result};
use crate::model::{LocalFile, LocalFileSource};
use crate::storage::LibraryService;

const EXTENSIONS: &[&str] = &["flac", "mp3", "opus", "ogg", "m4a", "aac", "wav"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanOptions {
    /// Trust a volume that is empty or lost its marker, and forget its files.
    pub force_prune: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkippedVolume {
    pub volume: String,
    pub reason: String,
}

/// A file or folder that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanError {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScanReport {
    pub volumes_scanned: Vec<String>,
    pub volumes_skipped: Vec<SkippedVolume>,
    /// Audio files seen.
    pub scanned: usize,
    pub unchanged: usize,
    pub added: usize,
    pub updated: usize,
    /// Files no longer there.
    pub pruned: usize,
    pub inbox_queued: usize,
    pub errors: Vec<ScanError>,
}

impl ScanReport {
    fn error(&mut self, path: &Path, error: impl ToString) {
        self.errors.push(ScanError {
            path: path.display().to_string(),
            error: error.to_string(),
        });
    }
}

/// Scan the named volumes, or all of them if `volumes` is empty. Volumes that
/// are unavailable are skipped and keep their indexed files.
pub fn scan_volumes(
    storage: &LocalStorage,
    volumes: &[String],
    options: ScanOptions,
) -> Result<ScanReport> {
    let all: Vec<String>;
    let names = if volumes.is_empty() {
        all = storage.config().local.keys().cloned().collect();
        &all
    } else {
        volumes
    };
    // Report a misspelled name before doing any work.
    for name in names {
        storage.volume(name)?;
    }
    let mut report = ScanReport::default();
    for name in names {
        let config = storage.volume(name)?;
        let skipped = storage.store().with(|store| {
            let mut library = store.library();
            match check_volume(&library, name, config)? {
                VolumeState::Missing(reason) => return Ok(Some(reason)),
                VolumeState::Emptied(reason) if !options.force_prune => return Ok(Some(reason)),
                VolumeState::Emptied(_) | VolumeState::Available => {}
            }
            if config.mode == StorageMode::Managed {
                ensure_marker(&mut library, name, &config.path)?;
            }
            Ok(None)
        })?;
        if let Some(reason) = skipped {
            log::warn!("skipping volume {name}: {reason}");
            let volume = name.clone();
            report
                .volumes_skipped
                .push(SkippedVolume { volume, reason });
            continue;
        }
        VolumeScan {
            storage,
            name,
            config,
            report: &mut report,
            seen: HashSet::new(),
        }
        .run()?;
        report.volumes_scanned.push(name.clone());
    }
    Ok(report)
}

struct VolumeScan<'a> {
    storage: &'a LocalStorage,
    name: &'a str,
    config: &'a LocalVolumeConfig,
    report: &'a mut ScanReport,
    seen: HashSet<String>,
}

impl VolumeScan<'_> {
    fn run(mut self) -> Result<()> {
        let root = &self.config.path;
        let mut complete = true;
        let walk = WalkDir::new(root).sort_by_file_name().into_iter();
        for entry in walk.filter_entry(|entry| entry.depth() == 0 || !is_hidden(entry)) {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    complete = false;
                    let path = error.path().unwrap_or(root).to_path_buf();
                    self.report.error(&path, error);
                    continue;
                }
            };
            if !entry.file_type().is_file() || !is_audio(entry.path()) {
                continue;
            }
            self.report.scanned += 1;
            let Some(rel_path) = relative_path(root, entry.path()) else {
                self.report
                    .error(entry.path(), "the path is not valid UTF-8");
                continue;
            };
            self.seen.insert(rel_path.clone());
            match self.scan_file(entry.path(), rel_path) {
                Ok(()) => {}
                // A problem with this file, not with the library.
                Err(error @ (DsotError::Io { .. } | DsotError::InvalidAudio(_))) => {
                    self.report.error(entry.path(), error);
                }
                Err(error) => return Err(error),
            }
        }
        if complete {
            self.prune()?;
        } else {
            log::warn!("volume {}: not pruning after read errors", self.name);
        }
        Ok(())
    }

    fn scan_file(&mut self, path: &Path, rel_path: String) -> Result<()> {
        let metadata = fs::metadata(path).map_err(DsotError::io(path))?;
        let (mtime_ms, byte_size) = (local::mtime_ms(&metadata), metadata.len());
        let store = self.storage.store();
        let known = store.with(|store| {
            let mut library = store.library();
            let known = library.local_file(self.name, &rel_path)?;
            Ok(match known {
                // Another device may have given the asset new tags, and so
                // another hash. This copy is then indexed as its own asset.
                Some(file)
                    if (file.mtime_ms, file.byte_size) == (mtime_ms, byte_size)
                        && library.has_seen_content(&file.blake3)? =>
                {
                    // The volume may have been (un)advertised since.
                    self.storage
                        .update_advertisement(&mut library, &file.blake3)?;
                    None
                }
                known => Some(known),
            })
        })?;
        let Some(known) = known else {
            self.report.unchanged += 1;
            return Ok(());
        };

        let probe = AudioProbe::read(path)?;
        let after = fs::metadata(path).map_err(DsotError::io(path))?;
        if (mtime_ms, byte_size) != (local::mtime_ms(&after), after.len()) {
            let message = "the file changed while it was read; scan again".to_string();
            return Err(DsotError::InvalidAudio(message));
        }
        let file = LocalFile {
            volume_name: self.name.to_string(),
            rel_path,
            blake3: probe.asset.blake3.clone(),
            source: LocalFileSource::Volume,
            mtime_ms,
            byte_size,
            last_accessed_ms: 0,
        };
        let queued = store.with(|store| {
            let mut library = store.library();
            let queued = index(&mut library, probe, path)?;
            // Recorded last, so an interrupted scan looks at the file again.
            library.upsert_local_file(&LocalFile {
                last_accessed_ms: library.now_ms(),
                ..file.clone()
            })?;
            self.storage
                .update_advertisement(&mut library, &file.blake3)?;
            if let Some(old) = known.as_ref().filter(|old| old.blake3 != file.blake3) {
                self.storage
                    .update_advertisement(&mut library, &old.blake3)?;
            }
            Ok(queued)
        })?;
        self.report.inbox_queued += usize::from(queued);
        if known.is_some() {
            self.report.updated += 1;
        } else {
            self.report.added += 1;
        }
        Ok(())
    }

    /// Forget files that are no longer in the volume.
    fn prune(&mut self) -> Result<()> {
        self.storage.store().with(|store| {
            let mut library = store.library();
            for file in library.local_files_in_volume(self.name)? {
                if self.seen.contains(&file.rel_path) {
                    continue;
                }
                library.remove_local_file(self.name, &file.rel_path)?;
                self.storage
                    .update_advertisement(&mut library, &file.blake3)?;
                self.report.pruned += 1;
            }
            Ok(())
        })
    }
}

/// Save the asset and link it to the catalog. Returns whether it was queued in
/// the inbox instead.
fn index(library: &mut LibraryService<'_>, probe: AudioProbe, path: &Path) -> Result<bool> {
    let AudioProbe { asset, tags } = probe;
    let mut asset = library
        .find_asset_by_blake3(&asset.blake3)?
        .unwrap_or(asset);
    if asset.recording_id.is_none() {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        asset.recording_id = matcher::link(library, &asset, &tags, &stem)?;
    }
    library.put(&asset)?;
    if asset.recording_id.is_some() {
        return Ok(false);
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    matcher::queue_unknown(library, asset.id, &name)
}

pub(super) fn is_hidden(entry: &DirEntry) -> bool {
    entry.file_name().to_string_lossy().starts_with('.')
}

pub(super) fn is_audio(path: &Path) -> bool {
    let extension = path.extension().and_then(|ext| ext.to_str());
    extension.is_some_and(|ext| {
        EXTENSIONS
            .iter()
            .any(|known| ext.eq_ignore_ascii_case(known))
    })
}

/// Path below `root` with `/` separators on every platform.
pub(super) fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let segments: Option<Vec<_>> = path
        .strip_prefix(root)
        .ok()?
        .iter()
        .map(|segment| segment.to_str())
        .collect();
    Some(segments?.join("/"))
}
