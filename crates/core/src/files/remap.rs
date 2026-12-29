//! Changes the path of a volume in `config.toml`.

use std::fs;
use std::io::Write;
use std::path::Path;

use toml_edit::{DocumentMut, Item, Table, value};
use uuid::Uuid;

use super::marker::read_marker;
use crate::config::DEFAULT_VOLUME;
use crate::error::{DsotError, Result};

/// Point a volume to `new_path`, keeping comments and formatting of the file.
///
/// `known_id` is the marker id seen on this volume before, if any. It lets a
/// wrong drive be refused even when the old path no longer exists.
pub fn remap_local_volume(
    config_path: &Path,
    volume: &str,
    new_path: &Path,
    known_id: Option<Uuid>,
) -> Result<()> {
    let config_io = |source| DsotError::ConfigIo {
        path: config_path.to_path_buf(),
        source,
    };
    let new_path = std::path::absolute(new_path).map_err(DsotError::io(new_path))?;
    if !new_path.is_dir() {
        return Err(DsotError::StorageUnavailable {
            name: volume.to_string(),
            reason: format!("{} is not a folder", new_path.display()),
        });
    }
    // Replace the file itself when the configured path is a symbolic link.
    let config_path = fs::canonicalize(config_path).map_err(config_io)?;
    let text = fs::read_to_string(&config_path).map_err(config_io)?;
    let mut document: DocumentMut = text.parse().map_err(|error| DsotError::ConfigSyntax {
        path: config_path.clone(),
        message: format!("{error}"),
    })?;
    let table = volume_table(&mut document, volume)?;

    let old_path = table.get("path").and_then(Item::as_str).map(Path::new);
    let old_id = match (known_id, old_path) {
        (Some(id), _) => Some(id),
        (None, Some(path)) => read_marker(path)?,
        (None, None) => None,
    };
    if let (Some(expected), Some(found)) = (old_id, read_marker(&new_path)?)
        && expected != found
    {
        return Err(DsotError::VolumeMarkerMismatch {
            volume: volume.to_string(),
            expected,
            found,
        });
    }

    let new_path = new_path.to_str().ok_or_else(|| DsotError::Backend {
        name: volume.to_string(),
        message: "the new path is not valid UTF-8".to_string(),
    })?;
    // Replacing only the value keeps the comments around it.
    match table.get_mut("path").and_then(Item::as_value_mut) {
        Some(path) => {
            let decor = path.decor().clone();
            *path = new_path.into();
            *path.decor_mut() = decor;
        }
        None => {
            table.insert("path", value(new_path));
        }
    }
    replace_file(&config_path, &document.to_string()).map_err(config_io)
}

/// The table of a volume. Only the built-in volume may lack one.
fn volume_table<'a>(
    document: &'a mut DocumentMut,
    volume: &str,
) -> Result<&'a mut dyn toml_edit::TableLike> {
    let not_configured = || DsotError::BackendNotConfigured(volume.to_string());
    let configured = document
        .get("storage")
        .and_then(|storage| storage.get("local")?.get(volume))
        .is_some();
    if !configured && volume != DEFAULT_VOLUME {
        return Err(not_configured());
    }
    let implicit = || {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    };
    document
        .entry("storage")
        .or_insert_with(implicit)
        .as_table_like_mut()
        .and_then(|storage| {
            storage
                .entry("local")
                .or_insert_with(implicit)
                .as_table_like_mut()
        })
        .and_then(|local| {
            local
                .entry(volume)
                .or_insert_with(|| Item::Table(Table::new()))
                .as_table_like_mut()
        })
        .ok_or_else(not_configured)
}

/// Replace atomically, keeping the permissions: the file may hold credentials.
fn replace_file(path: &Path, content: &str) -> std::io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let write = || {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temp)?;
        file.set_permissions(fs::metadata(path)?.permissions())?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, path)
    };
    let result = write();
    if result.is_err() {
        let _ = fs::remove_file(&temp); // may not exist
    }
    result
}
