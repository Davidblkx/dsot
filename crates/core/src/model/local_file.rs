//! Files on this device. Never synced.

use serde::Serialize;

use super::EntityId;

/// Who owns a local file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LocalFileSource {
    /// A file in a volume configured by the user.
    Volume,
    /// A download DSOT may remove to free space.
    Cache,
}

impl LocalFileSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Volume => "volume",
            Self::Cache => "cache",
        }
    }
}

/// A file found on this device, relative to its volume so the volume can be
/// mounted elsewhere without indexing it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalFile {
    pub volume_name: String,
    /// Path within the volume, always with `/` separators.
    pub rel_path: String,
    pub blake3: String,
    pub source: LocalFileSource,
    pub mtime_ms: i64,
    pub byte_size: u64,
    pub last_accessed_ms: i64,
}

impl LocalFile {
    /// Whether both are about the same path.
    pub fn is_same_place(&self, other: &Self) -> bool {
        (&self.volume_name, &self.rel_path) == (&other.volume_name, &other.rel_path)
    }
}

/// Marks an asset to be kept on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FilePin {
    pub asset_id: EntityId,
    pub pinned_at_ms: i64,
}
