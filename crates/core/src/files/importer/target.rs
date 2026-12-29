//! Checks where files are imported from and to.

use std::path::{Path, PathBuf};

use super::commit::Target;
use super::{ImportMode, ImportOptions};
use crate::config::StorageMode;
use crate::error::{DsotError, Result};
use crate::files::backend::require_managed;
use crate::files::health::{StorageHealth, check_volume};
use crate::files::local::LocalStorage;
use crate::files::marker::ensure_marker;

/// The volume to import into, if that is possible.
pub(super) fn prepare_target(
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
pub(super) fn check_source(target: &Target) -> Result<()> {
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
