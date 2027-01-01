//! Layered, resilient device configuration (see ADR 002).
//!
//! Every field is extracted individually from the merged value tree, so one bad
//! value only resets that field and never discards the rest of the file.

mod catalog;
pub mod edit;
mod env;
mod extract;
mod github;
mod http;
mod loader;
mod playback;
mod storage;
mod synced;
mod template;

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use bakunin_config::Value;
use serde::{Deserialize, Serialize};

pub use catalog::{CatalogConfig, DeezerConfig, DiscogsConfig};
pub use edit::{ConfigEditor, ConfigPatch};
pub use github::{DEFAULT_GITHUB_REPO, GitHubConfig, parse_github_repo};
pub use http::HttpConfig;
pub use loader::{ConfigLoadOptions, default_config_path, load};
pub use playback::PlaybackConfig;
pub use storage::{
    CACHE_VOLUME, DEFAULT_LAYOUT, DEFAULT_VOLUME, LocalVolumeConfig, MAX_MIRROR_CONCURRENT,
    PEERS_NAME, S3BackendConfig, Secret, StorageConfig, StorageMode, default_volume_path,
};
pub use synced::{SYNCED_KEYS, not_shared, parse_synced_setting};
pub use template::{DEFAULT_CONFIG_TEMPLATE, write_default_config};

/// The resolved configuration. Most of it belongs to this device, but the keys
/// in [`SYNCED_KEYS`] can come from the library, which all devices share.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DsotConfig {
    pub data_dir: PathBuf,
    pub device: DeviceConfig,
    pub log: LogConfig,
    pub network: NetworkConfig,
    pub musicbrainz: MusicBrainzConfig,
    pub catalog: CatalogConfig,
    pub storage: StorageConfig,
    pub http: HttpConfig,
    pub github: GitHubConfig,
    pub playback: PlaybackConfig,
    #[serde(skip)]
    raw: RawTree,
}

/// The merged value tree. It can hold credentials, so `Debug` hides it.
#[derive(Clone, PartialEq)]
struct RawTree(Value);

impl fmt::Debug for RawTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RawTree(..)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceConfig {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct LogConfig {
    pub level: LogLevel,
    pub file: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetworkConfig {
    pub enabled: bool,
    pub lazy: bool,
    pub headless: bool,
    /// When `false`, no relay or public address lookup is used: peers must be
    /// reachable through direct addresses.
    pub relay_enabled: bool,
    /// Self-hosted relay URLs. Empty selects Iroh's public relays.
    pub relay_urls: Vec<String>,
    /// Read priority of paired devices; lower is tried first.
    pub peer_priority: u16,
    /// Sync with the other devices after the start.
    pub auto_sync_on_start: bool,
    /// Seconds between regular syncs; 0 for none.
    pub auto_sync_interval_secs: u64,
    /// Sync once nothing changed on this device for so many seconds; 0 to not
    /// sync after changes.
    pub auto_sync_debounce_secs: u64,
}

impl NetworkConfig {
    /// Whether only settings differ that do not need a new connection.
    pub(crate) fn is_same_node(&self, other: &Self) -> bool {
        let other = Self {
            auto_sync_on_start: self.auto_sync_on_start,
            auto_sync_interval_secs: self.auto_sync_interval_secs,
            auto_sync_debounce_secs: self.auto_sync_debounce_secs,
            ..other.clone()
        };
        *self == other
    }
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            lazy: false,
            headless: false,
            relay_enabled: true,
            relay_urls: Vec::new(),
            peer_priority: 50,
            auto_sync_on_start: true,
            auto_sync_interval_secs: 900,
            auto_sync_debounce_secs: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct MusicBrainzConfig {
    pub contact: Option<String>,
    /// Server to use instead of musicbrainz.org.
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LogLevel {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [
            Self::Trace,
            Self::Debug,
            Self::Info,
            Self::Warn,
            Self::Error,
        ]
        .into_iter()
        .find(|level| s.eq_ignore_ascii_case(level.as_str()))
        .ok_or_else(|| format!("expected trace, debug, info, warn or error, got \"{s}\""))
    }
}

/// Non-fatal problem found while loading configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConfigWarning {
    /// The value has the wrong type or is out of range; the default is used.
    InvalidValue { key: String, reason: String },
    /// The key is not known to this version of DSOT (often a typo).
    UnknownKey { key: String },
}

impl ConfigWarning {
    pub fn key(&self) -> &str {
        match self {
            Self::InvalidValue { key, .. } | Self::UnknownKey { key } => key,
        }
    }
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue { key, reason } => write!(f, "invalid value for `{key}`: {reason}"),
            Self::UnknownKey { key } => write!(f, "unknown key `{key}`"),
        }
    }
}

/// Outcome of a lenient configuration load.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigLoadResult {
    pub config: DsotConfig,
    pub warnings: Vec<ConfigWarning>,
    /// Settings that the devices share at the moment, also if the environment
    /// has another value.
    pub synced_keys: Vec<String>,
    /// Settings that could be shared, but have a value in the environment.
    pub env_overridden_keys: Vec<String>,
}

impl DsotConfig {
    /// Read a merged raw value by dotted path, including keys unknown to this
    /// version. Returns `Value::None` when the path does not exist. Credentials
    /// are returned in plain text.
    pub fn get_raw(&self, dot_path: &str) -> Value {
        dot_path
            .split('.')
            .fold(self.raw.0.clone(), |value, key| value.get(key))
    }
}

#[cfg(test)]
mod tests;
