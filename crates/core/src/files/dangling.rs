//! Audio files in managed volumes that the library knows nothing about.
//!
//! Only looks at managed volumes, and only deletes what it is told to.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use super::health::{StorageHealth, check_volume};
use super::local::{LocalStorage, join_rel};
use super::placing::prune_empty_folders;
use super::scanner::{SkippedVolume, is_audio, is_hidden, relative_path};
use crate::config::{LocalVolumeConfig, StorageMode};
use crate::error::{DsotError, Result};
use crate::storage::LibraryService;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DanglingFile {
    pub volume: String,
    /// With `/` as separator on every platform.
    pub relative_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DanglingFilesReport {
    pub files: Vec<DanglingFile>,
    pub total_bytes: u64,
    /// Managed volumes that are not available right now.
    pub volumes_skipped: Vec<SkippedVolume>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DanglingFileRef {
    pub volume: String,
    pub relative_path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DeleteDanglingReport {
    pub deleted_count: usize,
    pub freed_bytes: u64,
    /// Files that were left alone, with the reason.
    pub skipped: Vec<String>,
}

/// Look for files in one managed volume, or in all of them.
pub fn find_dangling_files(
    storage: &LocalStorage,
    volume: Option<&str>,
) -> Result<DanglingFilesReport> {
    let names: Vec<&str> = match volume {
        Some(name) => {
            managed(storage, name)?;
            storage.volume_health(name)?.require(name)?;
            vec![name]
        }
        None => {
            let volumes = storage.config().local.iter();
            let managed = volumes.filter(|(_, config)| config.mode == StorageMode::Managed);
            managed.map(|(name, _)| name.as_str()).collect()
        }
    };
    let known = storage
        .store()
        .with(|store| known_paths(storage, &store.library()))?;
    let mut report = DanglingFilesReport::default();
    for name in names {
        if let StorageHealth::Unavailable { reason } = storage.volume_health(name)? {
            let volume = name.to_string();
            report
                .volumes_skipped
                .push(SkippedVolume { volume, reason });
            continue;
        }
        search(storage, name, &known, &mut report.files)?;
    }
    report.total_bytes = report.files.iter().map(|file| file.size_bytes).sum();
    Ok(report)
}

/// Delete files found before. Those that the library knows by now, or that are
/// not in a managed volume, are left alone.
pub fn delete_dangling_files(
    storage: &LocalStorage,
    targets: &[DanglingFileRef],
) -> Result<DeleteDanglingReport> {
    // The store stays locked, so that no file becomes known meanwhile.
    storage.store().with(|store| {
        let mut library = store.library();
        let known = known_paths(storage, &library)?;
        let mut volumes: BTreeMap<&str, Result<Root>> = BTreeMap::new();
        let mut report = DeleteDanglingReport::default();
        for target in targets {
            let name = target.volume.as_str();
            let root = volumes
                .entry(name)
                .or_insert_with(|| Root::open(storage, &library, name));
            let deleted = match root {
                Ok(root) => root.delete(&target.relative_path, &known),
                Err(error) => Err(error.to_string()),
            };
            match deleted {
                Ok(bytes) => {
                    report.deleted_count += 1;
                    report.freed_bytes += bytes;
                    forget(storage, &mut library, target)?;
                }
                Err(reason) => {
                    let path = &target.relative_path;
                    report.skipped.push(format!("{name}/{path}: {reason}"));
                }
            }
        }
        Ok(report)
    })
}

fn managed<'a>(storage: &'a LocalStorage, name: &str) -> Result<&'a LocalVolumeConfig> {
    let reason = match storage.config().local.get(name) {
        Some(config) if config.mode == StorageMode::Managed => return Ok(config),
        Some(_) => "is read-only",
        None if storage.config().s3.contains_key(name) => "is not on this device",
        None => return Err(DsotError::BackendNotConfigured(name.to_string())),
    };
    Err(DsotError::InvalidInput(format!(
        "storage \"{name}\" {reason}; only managed local volumes can be cleaned up"
    )))
}

/// Paths of indexed files that are in the library, whatever volume they were
/// indexed in: volumes can overlap.
fn known_paths(storage: &LocalStorage, library: &LibraryService<'_>) -> Result<HashSet<String>> {
    let mut known = HashSet::new();
    for (name, config) in &storage.config().local {
        let root = canonical(&config.path);
        for file in library.local_files_in_volume(name)? {
            if library.find_asset_by_blake3(&file.blake3)?.is_some() {
                known.insert(key(&join_rel(&root, &file.rel_path)));
            }
        }
    }
    Ok(known)
}

/// Some file systems ignore case, so spare files that only differ in it.
fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()) // not mounted
}

/// Folders of other volumes in a volume. Their files are none of its business.
fn nested_roots(storage: &LocalStorage, name: &str, root: &Path) -> Vec<PathBuf> {
    let others = storage.config().local.iter();
    others
        .filter(|(other, _)| *other != name)
        .map(|(_, config)| (canonical(&config.path), config.mode))
        .filter(|(path, mode)| {
            path.starts_with(root) && (path != root || *mode == StorageMode::ReadOnly)
        })
        .map(|(path, _)| path)
        .collect()
}

fn search(
    storage: &LocalStorage,
    name: &str,
    known: &HashSet<String>,
    found: &mut Vec<DanglingFile>,
) -> Result<()> {
    let root = canonical(&storage.volume(name)?.path);
    let nested = nested_roots(storage, name, &root);
    let walk = WalkDir::new(&root).sort_by_file_name().into_iter();
    let walk = walk.filter_entry(|entry| {
        let is_visible = entry.depth() == 0 || !is_hidden(entry);
        is_visible && !nested.iter().any(|root| root == entry.path())
    });
    for entry in walk {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                log::warn!("volume {name}: {error}");
                continue;
            }
        };
        let path = entry.path();
        if !entry.file_type().is_file() || !is_audio(path) || known.contains(&key(path)) {
            continue;
        }
        let (Some(relative_path), Ok(metadata)) = (relative_path(&root, path), entry.metadata())
        else {
            log::warn!("volume {name}: cannot check {}", path.display());
            continue;
        };
        found.push(DanglingFile {
            volume: name.to_string(),
            relative_path,
            size_bytes: metadata.len(),
        });
    }
    Ok(())
}

/// The folder of a managed volume that is available.
struct Root {
    path: PathBuf,
    nested: Vec<PathBuf>,
}

impl Root {
    fn open(storage: &LocalStorage, library: &LibraryService<'_>, name: &str) -> Result<Self> {
        let config = managed(storage, name)?;
        StorageHealth::from(check_volume(library, name, config)?).require(name)?;
        let path = canonical(&config.path);
        let nested = nested_roots(storage, name, &path);
        Ok(Self { path, nested })
    }

    /// Returns the size of the deleted file, or why it was left alone.
    fn delete(
        &self,
        relative_path: &str,
        known: &HashSet<String>,
    ) -> std::result::Result<u64, String> {
        let relative = Path::new(relative_path);
        let is_plain = |part: Component<'_>| match part {
            Component::Normal(name) => !name.to_string_lossy().starts_with('.'),
            _ => false,
        };
        if relative_path.is_empty() || !relative.components().all(is_plain) {
            return Err("not a path in the volume".to_string());
        }
        let path = self.path.join(relative);
        // Differs if there is a link on the way, which could lead anywhere.
        let folder = path.parent().unwrap_or(&self.path);
        if fs::canonicalize(folder).map_err(|error| error.to_string())? != folder {
            return Err("not a path in the volume".to_string());
        }
        if self.nested.iter().any(|root| path.starts_with(root)) {
            return Err("belongs to another volume".to_string());
        }
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if !metadata.is_file() || !is_audio(&path) {
            return Err("not an audio file".to_string());
        }
        if known.contains(&key(&path)) {
            return Err("the library uses this file".to_string());
        }
        fs::remove_file(&path).map_err(|error| error.to_string())?;
        prune_empty_folders(&self.path, &path);
        Ok(metadata.len())
    }
}

/// The file may have been indexed for something deleted from the library.
fn forget(
    storage: &LocalStorage,
    library: &mut LibraryService<'_>,
    target: &DanglingFileRef,
) -> Result<()> {
    let (volume, path) = (&target.volume, &target.relative_path);
    let Some(file) = library.local_file(volume, path)? else {
        return Ok(());
    };
    library.remove_local_file(volume, path)?;
    storage.update_advertisement(library, &file.blake3)
}
