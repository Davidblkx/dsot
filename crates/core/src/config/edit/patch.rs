//! Which settings to change. Everything left out stays as it is.
//!
//! Settings that can be unset are nested options: in JSON, `null` unsets them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Deserializer};

use crate::config::{LogLevel, Secret, StorageMode};

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigPatch {
    pub data_dir: Option<PathBuf>,
    pub device: Option<DevicePatch>,
    pub log: Option<LogPatch>,
    pub network: Option<NetworkPatch>,
    pub musicbrainz: Option<MusicBrainzPatch>,
    pub catalog: Option<CatalogPatch>,
    pub storage: Option<StoragePatch>,
    pub http: Option<HttpPatch>,
    pub github: Option<GitHubPatch>,
    pub playback: Option<PlaybackPatch>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DevicePatch {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LogPatch {
    pub level: Option<LogLevel>,
    #[serde(deserialize_with = "present")]
    pub file: Option<Option<PathBuf>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkPatch {
    pub enabled: Option<bool>,
    pub lazy: Option<bool>,
    pub headless: Option<bool>,
    pub relay_enabled: Option<bool>,
    pub relay_urls: Option<Vec<String>>,
    pub peer_priority: Option<u16>,
    pub auto_sync_on_start: Option<bool>,
    pub auto_sync_interval_secs: Option<u64>,
    pub auto_sync_debounce_secs: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MusicBrainzPatch {
    #[serde(deserialize_with = "present")]
    pub contact: Option<Option<String>>,
    #[serde(deserialize_with = "present")]
    pub base_url: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CatalogPatch {
    pub providers: Option<Vec<String>>,
    pub deezer: Option<DeezerPatch>,
    pub discogs: Option<DiscogsPatch>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeezerPatch {
    pub enabled: Option<bool>,
    #[serde(deserialize_with = "present")]
    pub base_url: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiscogsPatch {
    pub enabled: Option<bool>,
    #[serde(deserialize_with = "present")]
    pub token: Option<Option<Secret>>,
    #[serde(deserialize_with = "present")]
    pub base_url: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StoragePatch {
    pub cache_max_bytes: Option<u64>,
    pub cache_priority: Option<u16>,
    pub mirror_max_concurrent: Option<u64>,
    pub mirror_max_bytes_per_sec: Option<u64>,
    /// Volumes to add or change, by name.
    pub local: BTreeMap<String, LocalVolumePatch>,
    pub remove_local: Vec<String>,
    /// Backends to add or change, by name.
    pub s3: BTreeMap<String, S3BackendPatch>,
    pub remove_s3: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalVolumePatch {
    pub path: Option<PathBuf>,
    pub priority: Option<u16>,
    pub mode: Option<StorageMode>,
    pub layout: Option<String>,
    pub advertise_to_peers: Option<bool>,
    pub no_metadata: Option<bool>,
    pub auto_mirror: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct S3BackendPatch {
    pub bucket: Option<String>,
    pub region: Option<String>,
    #[serde(deserialize_with = "present")]
    pub endpoint: Option<Option<String>>,
    #[serde(deserialize_with = "present")]
    pub prefix: Option<Option<String>>,
    pub priority: Option<u16>,
    pub mode: Option<StorageMode>,
    pub path_style: Option<bool>,
    pub no_metadata: Option<bool>,
    pub auto_mirror: Option<bool>,
    #[serde(deserialize_with = "present")]
    pub access_key_id: Option<Option<Secret>>,
    #[serde(deserialize_with = "present")]
    pub secret_access_key: Option<Option<Secret>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HttpPatch {
    pub enabled: Option<bool>,
    pub bind: Option<String>,
    pub auth_required: Option<bool>,
    pub secure_cookies: Option<bool>,
    #[serde(deserialize_with = "present")]
    pub web_dir: Option<Option<PathBuf>>,
    #[serde(deserialize_with = "present")]
    pub web_release_url: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GitHubPatch {
    #[serde(deserialize_with = "present")]
    pub token: Option<Option<Secret>>,
    pub repo: Option<String>,
    pub default_labels: Option<Vec<String>>,
    #[serde(deserialize_with = "present")]
    pub base_url: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlaybackPatch {
    pub queue_prune_min_duration_secs: Option<u64>,
    pub queue_prune_min_tracks: Option<u64>,
    pub queue_max_saved: Option<u64>,
}

/// Tell `null` apart from a missing field.
fn present<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::deserialize(deserializer).map(Some)
}
