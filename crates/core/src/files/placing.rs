//! Adds files to a volume without ever replacing one.

use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::hash;
use super::local::join_rel;
use crate::error::{DsotError, Result};

/// Where a file can go, as a relative path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Slot {
    /// This file already has the content.
    Same(String),
    Free(String),
}

/// Whether there is something at a path, broken links included.
pub(super) fn is_taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// The name used when another file already has the preferred one.
pub(super) fn alternative(preferred: &str, blake3: &str) -> String {
    let short = blake3.get(..8).unwrap_or(blake3);
    match preferred.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem} [{short}].{ext}"),
        None => format!("{preferred} [{short}]"),
    }
}

/// Find a place for some content: the preferred path, or a name with part of
/// its hash if that is taken by something else.
pub(super) fn find_slot(root: &Path, preferred: &str, blake3: &str) -> Result<Slot> {
    let alternative = alternative(preferred, blake3);
    for rel_path in [preferred, &alternative] {
        let target = join_rel(root, rel_path);
        if !is_taken(&target) {
            return Ok(Slot::Free(rel_path.to_string()));
        }
        if target.is_file() && hash::hash_file(&target)? == blake3 {
            return Ok(Slot::Same(rel_path.to_string()));
        }
    }
    Err(DsotError::Io {
        path: join_rel(root, &alternative),
        source: std::io::ErrorKind::AlreadyExists.into(),
    })
}

/// A hidden copy in the volume that has no name yet. Deleted unless placed.
#[derive(Debug)]
pub(super) struct Staged {
    root: PathBuf,
    path: PathBuf,
}

impl Staged {
    /// Copy `source`, which must still have the expected content.
    pub(super) fn copy(root: &Path, source: &Path, blake3: &str) -> Result<Self> {
        let path = root.join(format!(".dsot-{}.tmp", Uuid::new_v4()));
        let mut file = fs::File::create_new(&path).map_err(DsotError::io(&path))?;
        let staged = Self {
            root: root.to_path_buf(),
            path,
        };
        hash::expect(blake3, hash::copy_hashing(source, &mut file)?)?;
        file.sync_all().map_err(DsotError::io(&staged.path))?;
        Ok(staged)
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Take the place of an existing file.
    pub(super) fn replace(self, target: &Path) -> Result<()> {
        fs::rename(&self.path, target).map_err(DsotError::io(target))
    }

    pub(super) fn place(self, rel_path: &str) -> Result<()> {
        let target = join_rel(&self.root, rel_path);
        create_parent(&target)?;
        fs::rename(&self.path, &target).map_err(DsotError::io(&target))
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path); // gone if it was placed
    }
}

pub(super) fn create_parent(path: &Path) -> Result<()> {
    path.parent().map_or(Ok(()), |folder| {
        fs::create_dir_all(folder).map_err(DsotError::io(folder))
    })
}

/// Remove the folders below `root` that `path` was the last file of, and
/// return how many there were.
pub(super) fn prune_empty_folders(root: &Path, path: &Path) -> usize {
    let mut removed = 0;
    let mut folder = path.parent();
    while let Some(empty) = folder.filter(|folder| *folder != root && folder.starts_with(root)) {
        if fs::remove_dir(empty).is_err() {
            break; // not empty
        }
        removed += 1;
        folder = empty.parent();
    }
    removed
}
