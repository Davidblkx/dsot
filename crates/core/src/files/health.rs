use std::fs;
use std::path::Path;

use serde::Serialize;

use super::marker::read_marker;
use crate::config::{LocalVolumeConfig, StorageMode};
use crate::error::{DsotError, Result};
use crate::storage::LibraryService;

/// Whether a storage can be used right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum StorageHealth {
    Available,
    Unavailable { reason: String },
}

impl StorageHealth {
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }

    pub const fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }

    /// Turn `Unavailable` into an error about the storage called `name`.
    pub fn require(self, name: &str) -> Result<()> {
        match self {
            Self::Available => Ok(()),
            Self::Unavailable { reason } => Err(DsotError::StorageUnavailable {
                name: name.to_string(),
                reason,
            }),
        }
    }
}

/// Health of a local volume, keeping apart what a user may override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum VolumeState {
    Available,
    /// Not there, or another drive.
    Missing(String),
    /// Looks like an unmounted drive, unless its files were really removed.
    Emptied(String),
}

impl From<VolumeState> for StorageHealth {
    fn from(state: VolumeState) -> Self {
        match state {
            VolumeState::Available => Self::Available,
            VolumeState::Missing(reason) | VolumeState::Emptied(reason) => {
                Self::Unavailable { reason }
            }
        }
    }
}

/// Check that a volume is mounted and is the one seen before.
pub(super) fn check_volume(
    library: &LibraryService<'_>,
    name: &str,
    config: &LocalVolumeConfig,
) -> Result<VolumeState> {
    let path = &config.path;
    if !path.is_dir() {
        let reason = format!("path unavailable: {}", path.display());
        return Ok(VolumeState::Missing(reason));
    }
    let is_empty = match is_empty_dir(path) {
        Ok(is_empty) => is_empty,
        Err(error) => return Ok(VolumeState::Missing(format!("cannot read folder: {error}"))),
    };
    let marker = match read_marker(path) {
        Ok(marker) => marker,
        Err(error) => return Ok(VolumeState::Missing(error.to_string())),
    };
    let expected = library.volume_id(name)?;
    Ok(match (marker, expected) {
        (Some(found), Some(expected)) if found != expected => VolumeState::Missing(format!(
            "another volume is mounted at {} (id {found}, expected {expected})",
            path.display()
        )),
        (Some(_), _) => VolumeState::Available,
        (None, Some(_)) if config.mode == StorageMode::Managed => VolumeState::Emptied(format!(
            "{} is missing its .dsot-volume marker; is the volume mounted?",
            path.display()
        )),
        _ if is_empty && library.volume_has_files(name)? => VolumeState::Emptied(format!(
            "{} is empty but had indexed files; is the volume mounted?",
            path.display()
        )),
        _ => VolumeState::Available,
    })
}

fn is_empty_dir(path: &Path) -> std::io::Result<bool> {
    Ok(fs::read_dir(path)?.next().transpose()?.is_none())
}
