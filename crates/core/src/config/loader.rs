//! Layered loading: defaults → OS config file → `--config` file → environment
//! → explicit overrides.

use std::path::{Path, PathBuf};

use bakunin_config::config_layer::{ConfigLayerError, FileHandler, handlers::TomlFileHandler};
use bakunin_config::{BakuninConfig, BakuninError, Value};

use super::{
    ConfigLoadResult, ConfigWarning, DeviceConfig, DsotConfig, LogConfig, MusicBrainzConfig,
    NetworkConfig, env, extract,
};
use crate::error::{DsotError, Result};

const APP_DIR: &str = "dsot";
const DEFAULT_DEVICE_NAME: &str = "dsot-device";

/// Inputs for [`load`]. `Default` is hermetic: no files and no environment.
#[derive(Debug, Clone, Default)]
pub struct ConfigLoadOptions {
    /// OS-level config file; silently skipped when it does not exist.
    pub os_config_path: Option<PathBuf>,
    /// Explicit config file (`--config`); must exist.
    pub config_path: Option<PathBuf>,
    /// Explicit `data_dir` override (`--data-dir`), above every other layer.
    pub data_dir: Option<PathBuf>,
    /// Environment variables to consider.
    pub env: Vec<(String, String)>,
}

impl ConfigLoadOptions {
    /// Use the real OS config file and process environment.
    pub fn from_system() -> Self {
        Self {
            os_config_path: default_config_path(),
            env: std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                .collect(),
            ..Self::default()
        }
    }
}

/// `<os_config_dir>/dsot/config.toml`, when the platform defines a config dir.
pub fn default_config_path() -> Option<PathBuf> {
    sysdirs::config_dir().map(|dir| dir.join(APP_DIR).join("config.toml"))
}

/// Load configuration leniently: only unreadable files and TOML syntax errors
/// fail; everything else is reported through `warnings`.
pub fn load(options: &ConfigLoadOptions) -> Result<ConfigLoadResult> {
    let mut warnings: Vec<ConfigWarning> = Vec::new();
    let mut config = defaults(&options.env);

    let mut layers = BakuninConfig::new().with_memory_layer("defaults", default_tree(&config));
    if let Some(path) = options.os_config_path.as_deref().filter(|p| p.exists()) {
        layers.add_memory_layer("os", read_toml(path)?);
    }
    if let Some(path) = options.config_path.as_deref() {
        layers.add_memory_layer("explicit", read_toml(path)?);
    }
    layers.add_memory_layer("env", env::layer(&options.env, &mut warnings));
    if let Some(dir) = &options.data_dir {
        layers.add_memory_layer("overrides", tree([("data_dir", path_value(dir))]));
    }

    config.raw = layers
        .build_value(false)
        .map_err(|e| DsotError::ConfigLoad(e.to_string()))?;
    extract::apply(&mut config, &mut warnings);
    if let Some(dir) = &options.data_dir {
        config.data_dir.clone_from(dir); // keep non-UTF-8 paths intact
    }
    Ok(ConfigLoadResult { config, warnings })
}

fn read_toml(path: &Path) -> Result<Value> {
    let owned = path.to_path_buf();
    TomlFileHandler::read(&owned).map_err(|error| match error {
        BakuninError::IoError(source)
        | BakuninError::ConfigLayerError(ConfigLayerError::IOError(source)) => {
            DsotError::ConfigIo {
                path: owned.clone(),
                source,
            }
        }
        other => DsotError::ConfigSyntax {
            path: owned.clone(),
            message: other.to_string(),
        },
    })
}

fn defaults(env: &[(String, String)]) -> DsotConfig {
    let hostname = env
        .iter()
        .find(|(name, value)| name == "HOSTNAME" && !value.trim().is_empty())
        .map(|(_, value)| value.trim().to_string());
    DsotConfig {
        data_dir: sysdirs::data_dir()
            .map_or_else(|| PathBuf::from("./.dsot"), |dir| dir.join(APP_DIR)),
        device: DeviceConfig {
            name: hostname.unwrap_or_else(|| DEFAULT_DEVICE_NAME.to_string()),
        },
        log: LogConfig::default(),
        network: NetworkConfig::default(),
        musicbrainz: MusicBrainzConfig::default(),
        raw: Value::new_map(),
    }
}

/// Defaults as a raw tree, so `get_raw` also reports defaulted values.
fn default_tree(config: &DsotConfig) -> Value {
    let network = &config.network;
    tree([
        ("data_dir", path_value(&config.data_dir)),
        (
            "device",
            tree([("name", Value::from(config.device.name.as_str()))]),
        ),
        (
            "log",
            tree([("level", Value::from(config.log.level.as_str()))]),
        ),
        (
            "network",
            tree([
                ("enabled", Value::from(network.enabled)),
                ("lazy", Value::from(network.lazy)),
                ("headless", Value::from(network.headless)),
                ("relay_enabled", Value::from(network.relay_enabled)),
                ("relay_urls", Value::new_array()),
            ]),
        ),
    ])
}

fn path_value(path: &Path) -> Value {
    Value::from(path.to_string_lossy().into_owned())
}

fn tree<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}
