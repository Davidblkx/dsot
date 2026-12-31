//! Moves the files of a managed volume to where its layout wants them.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::Serialize;
use uuid::Uuid;

use super::backend::require_managed;
use super::health::{StorageHealth, check_volume};
use super::local::{LocalStorage, join_rel, mtime_ms};
use super::marker::ensure_marker;
use super::placing::{alternative, create_parent, is_taken, prune_empty_folders};
use super::{AssetProblem, naming};
use crate::config::LocalVolumeConfig;
use crate::error::{DsotError, Result};
use crate::model::{EntityId, LocalFile};
use crate::progress::Progress;
use crate::storage::LibraryService;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OrganizeOptions {
    /// Only report what would be moved.
    pub dry_run: bool,
}

/// A file and its new path, both relative to the volume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlannedMove {
    pub asset_id: EntityId,
    pub from: String,
    pub to: String,
    #[serde(skip)]
    blake3: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct OrganizeReport {
    pub moved: usize,
    /// Files already in place, or unknown to the catalog.
    pub unchanged: usize,
    pub removed_dirs: usize,
    /// Every move that is wanted, also after it was done.
    pub planned: Vec<PlannedMove>,
    /// Files that were left alone, by relative path.
    pub errors: Vec<AssetProblem>,
    /// Ended early, because it was cancelled.
    pub stopped: bool,
}

impl OrganizeReport {
    fn error(&mut self, rel_path: &str, reason: impl ToString) {
        self.errors.push(AssetProblem {
            item: rel_path.to_string(),
            reason: reason.to_string(),
        });
    }
}

/// Rename the files of a managed volume after the current catalog and layout.
/// Their content is neither read nor changed.
pub fn organize_volume(
    storage: &LocalStorage,
    volume_name: &str,
    options: OrganizeOptions,
) -> Result<OrganizeReport> {
    organize_volume_watched(storage, volume_name, options, &Progress::default())
}

/// Like [`organize_volume`]. Counts files that are to be moved.
pub fn organize_volume_watched(
    storage: &LocalStorage,
    volume_name: &str,
    options: OrganizeOptions,
    progress: &Progress,
) -> Result<OrganizeReport> {
    let config = storage.volume(volume_name)?;
    require_managed(volume_name, config.mode)?;
    let mut report = OrganizeReport::default();
    storage.store().with(|store| {
        let mut library = store.library();
        let state = check_volume(&library, volume_name, config)?;
        StorageHealth::from(state).require(volume_name)?;
        if !options.dry_run {
            ensure_marker(&mut library, volume_name, &config.path)?;
        }
        plan(&library, volume_name, config, &mut report)
    })?;
    if !options.dry_run {
        progress.add_total(report.planned.len());
        execute(storage, volume_name, &mut report, progress)?;
    }
    Ok(report)
}

/// A file that is not where it should be.
struct Misplaced {
    file: LocalFile,
    asset_id: EntityId,
    wanted: String,
}

fn plan(
    library: &LibraryService<'_>,
    volume: &str,
    config: &LocalVolumeConfig,
    report: &mut OrganizeReport,
) -> Result<()> {
    let mut files = library.local_files_in_volume(volume)?;
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    let mut taken = BTreeSet::new();
    let mut misplaced = Vec::new();
    for file in files {
        if let Err(reason) = check_unchanged(&config.path, &file) {
            report.error(&file.rel_path, reason);
            taken.insert(file.rel_path);
            continue;
        }
        match find_misplaced(library, config, &file)? {
            Some((asset_id, wanted)) => misplaced.push(Misplaced {
                file,
                asset_id,
                wanted,
            }),
            None => {
                report.unchanged += 1;
                taken.insert(file.rel_path);
            }
        }
    }
    // Paths that are in use now, but will be free.
    let leaving: BTreeSet<_> = misplaced.iter().map(|m| m.file.rel_path.clone()).collect();
    for Misplaced {
        file,
        asset_id,
        wanted,
    } in misplaced
    {
        let is_free = |path: &String| {
            let on_disk = join_rel(&config.path, path);
            let is_same = is_same_file(&join_rel(&config.path, &file.rel_path), &on_disk);
            !taken.contains(path) && (leaving.contains(path) || is_same || !is_taken(&on_disk))
        };
        let other = alternative(&wanted, &file.blake3);
        let Some(to) = [wanted, other].into_iter().find(is_free) else {
            report.error(&file.rel_path, "other files have the name it should get");
            taken.insert(file.rel_path);
            continue;
        };
        taken.insert(to.clone());
        if to == file.rel_path {
            report.unchanged += 1;
            continue;
        }
        report.planned.push(PlannedMove {
            asset_id,
            from: file.rel_path,
            to,
            blake3: file.blake3,
        });
    }
    Ok(())
}

fn check_unchanged(root: &Path, file: &LocalFile) -> std::result::Result<(), String> {
    let metadata = fs::metadata(join_rel(root, &file.rel_path))
        .map_err(|error| format!("cannot access the file: {error}"))?;
    if metadata.len() != file.byte_size || mtime_ms(&metadata) != file.mtime_ms {
        return Err("changed since the last scan; scan the volume first".to_string());
    }
    Ok(())
}

/// The path a file should have, unless it is fine where it is. Files that are
/// not linked to the catalog stay, as any other name would say less.
fn find_misplaced(
    library: &LibraryService<'_>,
    config: &LocalVolumeConfig,
    file: &LocalFile,
) -> Result<Option<(EntityId, String)>> {
    let Some(asset) = library.find_asset_by_blake3(&file.blake3)? else {
        return Ok(None);
    };
    let Some(recording) = naming::recording_of(library, &asset)? else {
        return Ok(None);
    };
    let render = |placement: Option<&_>| {
        let fields = naming::fields(library, &asset, &recording, placement)?;
        naming::render(&file.volume_name, config, &fields)
    };
    for placement in library.placements_of(recording.id)? {
        if render(Some(&placement))? == file.rel_path {
            return Ok(None);
        }
    }
    let placement = naming::placement_of_file(library, file, &recording)?;
    let wanted = render(placement.as_ref())?;
    Ok((wanted != file.rel_path).then_some((asset.id, wanted)))
}

/// Do the planned moves in an order where no file is in the way of another.
fn execute(
    storage: &LocalStorage,
    volume: &str,
    report: &mut OrganizeReport,
    progress: &Progress,
) -> Result<()> {
    let root = &storage.volume(volume)?.path;
    let mut waiting: Vec<usize> = (0..report.planned.len()).collect();
    while !waiting.is_empty() {
        let before = waiting.len();
        let mut blocked = Vec::new();
        for index in waiting {
            if progress.is_cancelled() {
                report.stopped = true;
                return Ok(());
            }
            let PlannedMove { from, to, .. } = &report.planned[index];
            let (source, target) = (join_rel(root, from), join_rel(root, to));
            if is_taken(&target) && !is_same_file(&source, &target) {
                blocked.push(index);
                continue;
            }
            match move_file(storage, volume, root, &report.planned[index]) {
                Ok(()) => {
                    progress.advance();
                    report.moved += 1;
                    report.removed_dirs += prune_empty_folders(root, &source);
                }
                Err(error @ DsotError::Io { .. }) => {
                    let from = from.clone();
                    report.error(&from, error);
                }
                Err(error) => return Err(error),
            }
        }
        if blocked.len() == before {
            // Files that want each other's names. One of them makes room.
            let first = &mut report.planned[blocked[0]];
            let other = alternative(&first.to, &first.blake3);
            if other == first.to || is_taken(&join_rel(root, &other)) {
                let from = first.from.clone();
                report.error(&from, "another file is in the way");
                blocked.remove(0);
            } else {
                first.to = other;
            }
        }
        waiting = blocked;
    }
    Ok(())
}

fn move_file(
    storage: &LocalStorage,
    volume: &str,
    root: &Path,
    planned: &PlannedMove,
) -> Result<()> {
    let (source, target) = (join_rel(root, &planned.from), join_rel(root, &planned.to));
    create_parent(&target)?;
    if is_same_file(&source, &target) {
        // Only the case differs, which some file systems would ignore.
        let temp = source.with_file_name(format!(".dsot-{}.tmp", Uuid::new_v4()));
        fs::rename(&source, &temp).map_err(DsotError::io(&source))?;
        if let Err(error) = fs::rename(&temp, &target) {
            let _ = fs::rename(&temp, &source); // the first error matters more
            return Err(DsotError::io(&target)(error));
        }
    } else {
        fs::rename(&source, &target).map_err(DsotError::io(&source))?;
    }
    let recorded = storage.store().with(|store| {
        let mut library = store.library();
        library.rename_local_file(volume, &planned.from, &planned.to)
    });
    if recorded.is_err() {
        let _ = fs::rename(&target, &source); // stay in line with the index
    }
    recorded
}

/// Whether two spellings of a path lead to one file, ignoring case.
fn is_same_file(a: &Path, b: &Path) -> bool {
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    if lower(a) != lower(b) {
        return false;
    }
    #[cfg(unix)]
    let identity = |path: &Path| {
        use std::os::unix::fs::MetadataExt;
        fs::symlink_metadata(path).map(|metadata| (metadata.dev(), metadata.ino()))
    };
    #[cfg(not(unix))]
    let identity = |path: &Path| fs::canonicalize(path);
    matches!((identity(a), identity(b)), (Ok(a), Ok(b)) if a == b)
}
