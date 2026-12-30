//! `[storage]`: local volumes, the download cache and S3-compatible backends.

mod credentials;
mod parse;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize, Serializer};

use super::DsotConfig;
pub(super) use credentials::is_credential_variable;
pub(super) use parse::{apply, default_tree, secret};

/// Volume every device has without configuring anything.
pub const DEFAULT_VOLUME: &str = "default";
/// Reserved name of the download cache.
pub const CACHE_VOLUME: &str = "_cache";
/// Reserved name standing for all paired devices.
pub const PEERS_NAME: &str = "peers";
/// Most files that can be mirrored at the same time.
pub const MAX_MIRROR_CONCURRENT: usize = 8;
pub const DEFAULT_LAYOUT: &str = "{artist}/{album}/{disc}-{track:02} - {title}.{ext}";

/// Whether DSOT may add and remove files in a storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageMode {
    ReadOnly,
    Managed,
}

impl StorageMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read_only",
            Self::Managed => "managed",
        }
    }
}

impl fmt::Display for StorageMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What is shown instead of a credential.
const HIDDEN: &str = "***";

/// A credential. Hidden by `Debug` and when serialized.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Whether this is only what a user interface got to see of a credential.
    pub(super) fn is_placeholder(&self) -> bool {
        matches!(self.0.as_str(), HIDDEN | "[REDACTED]")
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(HIDDEN)
    }
}

impl Serialize for Secret {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(HIDDEN)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StorageConfig {
    /// Size the download cache is pruned to.
    pub cache_max_bytes: u64,
    pub cache_priority: u16,
    /// Files mirrored at the same time.
    pub mirror_max_concurrent: usize,
    /// Limit for all mirrored files together; 0 for none.
    pub mirror_max_bytes_per_sec: u64,
    pub local: BTreeMap<String, LocalVolumeConfig>,
    pub s3: BTreeMap<String, S3BackendConfig>,
}

impl Default for StorageConfig {
    /// Without the default volume, whose path depends on the data directory.
    fn default() -> Self {
        Self {
            cache_max_bytes: 10 * 1024 * 1024 * 1024,
            cache_priority: 20,
            mirror_max_concurrent: 1,
            mirror_max_bytes_per_sec: 0,
            local: BTreeMap::new(),
            s3: BTreeMap::new(),
        }
    }
}

impl StorageConfig {
    /// Whether both only differ in how they mirror, which can change any time.
    pub(crate) fn has_same_storages(&self, other: &Self) -> bool {
        self.without_mirroring() == other.without_mirroring()
    }

    fn without_mirroring(&self) -> Self {
        let defaults = Self::default();
        let mut config = Self {
            mirror_max_concurrent: defaults.mirror_max_concurrent,
            mirror_max_bytes_per_sec: defaults.mirror_max_bytes_per_sec,
            ..self.clone()
        };
        for volume in config.local.values_mut() {
            volume.auto_mirror = false;
        }
        for backend in config.s3.values_mut() {
            backend.auto_mirror = false;
        }
        config
    }

    /// Storages that get a copy of every file, by name.
    pub fn auto_mirrored(&self) -> Vec<String> {
        let local = self.local.iter().filter(|(_, volume)| volume.auto_mirror);
        let s3 = self.s3.iter().filter(|(_, backend)| backend.auto_mirror);
        let names = local.map(|(name, _)| name).chain(s3.map(|(name, _)| name));
        names.cloned().collect()
    }
}

/// A folder with audio files, possibly on a removable or network drive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalVolumeConfig {
    pub path: PathBuf,
    /// Lower is tried first.
    pub priority: u16,
    pub mode: StorageMode,
    /// Template for the paths of files DSOT adds.
    pub layout: String,
    /// Offer the files of this volume to paired devices.
    pub advertise_to_peers: bool,
    /// Never write tags into the files of this volume. Always the case for
    /// read-only volumes.
    pub no_metadata: bool,
    /// Get a copy of every file in the library. Only for managed volumes.
    pub auto_mirror: bool,
}

impl LocalVolumeConfig {
    pub fn new(path: impl Into<PathBuf>, mode: StorageMode) -> Self {
        Self {
            path: path.into(),
            priority: 10,
            mode,
            layout: DEFAULT_LAYOUT.to_string(),
            advertise_to_peers: true,
            no_metadata: matches!(mode, StorageMode::ReadOnly),
            auto_mirror: false,
        }
    }
}

/// A bucket on AWS S3 or a compatible service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct S3BackendConfig {
    /// Base URL of the service; AWS if not set.
    pub endpoint: Option<String>,
    pub region: String,
    pub bucket: String,
    pub prefix: Option<String>,
    /// Lower is tried first.
    pub priority: u16,
    pub mode: StorageMode,
    /// Put the bucket name in the path instead of the host name.
    pub path_style: bool,
    /// Keep files with a copy here as they are: writing tags would change
    /// their content hash, so the copy would no longer be one.
    pub no_metadata: bool,
    /// Get a copy of every file in the library. Only for managed buckets.
    pub auto_mirror: bool,
    pub access_key_id: Option<Secret>,
    pub secret_access_key: Option<Secret>,
}

impl S3BackendConfig {
    pub fn new(bucket: impl Into<String>) -> Self {
        Self {
            endpoint: None,
            region: "us-east-1".to_string(),
            bucket: bucket.into(),
            prefix: None,
            priority: 100,
            mode: StorageMode::Managed,
            path_style: false,
            no_metadata: true,
            auto_mirror: false,
            access_key_id: None,
            secret_access_key: None,
        }
    }
}

/// `<os_audio_dir>/dsot`, or a folder in the data directory on systems without
/// a music folder.
pub fn default_volume_path(data_dir: &Path) -> PathBuf {
    sysdirs::audio_dir().map_or_else(|| data_dir.join("music"), |dir| dir.join("dsot"))
}

/// Fill in the default volume once the data directory is known.
pub(super) fn resolve_default_volume(config: &mut DsotConfig) {
    let path = default_volume_path(&config.data_dir);
    let volume = config
        .storage
        .local
        .entry(DEFAULT_VOLUME.to_string())
        .or_insert_with(|| LocalVolumeConfig::new("", StorageMode::Managed));
    if volume.path.as_os_str().is_empty() {
        volume.path = path;
    }
}

#[cfg(test)]
mod tests;
