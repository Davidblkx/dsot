//! `.dsot-volume`: identifies a managed volume wherever it is mounted.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use uuid::Uuid;

use crate::error::{DsotError, Result};
use crate::storage::LibraryService;

pub const MARKER_FILE: &str = ".dsot-volume";

/// Identifier stored at the root of a volume, if it has one.
pub(super) fn read_marker(root: &Path) -> Result<Option<Uuid>> {
    let path = root.join(MARKER_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(DsotError::Io { path, source }),
    };
    let document = text.parse::<toml_edit::DocumentMut>().ok();
    let id = document
        .as_ref()
        .and_then(|document| document.get("volume_id")?.as_str())
        .and_then(|id| Uuid::parse_str(id).ok());
    id.map(Some)
        .ok_or_else(|| DsotError::CorruptMetadata(format!("{} is damaged", path.display())))
}

/// Mark a managed volume, or adopt the marker it already has, and remember it.
pub(super) fn ensure_marker(
    library: &mut LibraryService<'_>,
    name: &str,
    root: &Path,
) -> Result<()> {
    let expected = library.volume_id(name)?;
    let id = match read_marker(root)? {
        Some(id) => id,
        None => {
            let id = expected.unwrap_or_else(Uuid::new_v4);
            write_marker(root, id)?;
            id
        }
    };
    match expected {
        None => library.set_volume_id(name, id),
        Some(expected) if expected != id => Err(DsotError::VolumeMarkerMismatch {
            volume: name.to_string(),
            expected,
            found: id,
        }),
        Some(_) => Ok(()),
    }
}

fn write_marker(root: &Path, id: Uuid) -> Result<()> {
    let path = root.join(MARKER_FILE);
    let write = || {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        writeln!(
            file,
            "# Identifies this DSOT volume. Do not delete or copy."
        )?;
        writeln!(file, "volume_id = \"{id}\"")?;
        file.sync_all()
    };
    write().map_err(DsotError::io(&path))
}
