//! State shared by all commands: configuration, output format and storage.

use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use dsot_core::DsotError;
use dsot_core::config::{self, ConfigLoadOptions, ConfigLoadResult, DsotConfig};
use dsot_core::files::LocalStorage;
use dsot_core::logging::{self, LoggingOptions};
use dsot_core::network::{DeviceIdentity, DsotNode, open_device};
use dsot_core::storage::{DsotStore, SharedStore, read_synced_settings};
use serde::Serialize;

/// Where configuration comes from, as selected by the global flags.
pub struct ConfigSources {
    options: ConfigLoadOptions,
}

impl ConfigSources {
    pub fn new(config_path: Option<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        Self {
            options: ConfigLoadOptions {
                config_path,
                data_dir,
                ..ConfigLoadOptions::from_system()
            },
        }
    }

    pub fn load(&self) -> Result<ConfigLoadResult> {
        Ok(config::load(&self.options)?)
    }

    /// Like [`Self::load`], with the settings that all devices share. Works
    /// while another process uses the library.
    pub fn load_with_synced(&self) -> Result<ConfigLoadResult> {
        let loaded = self.load()?;
        Ok(match read_synced_settings(&loaded.config.data_dir) {
            Ok(settings) => loaded.with_synced(&settings),
            Err(error) => {
                eprintln!("warning: cannot read the synced settings: {error}");
                loaded
            }
        })
    }

    pub const fn options(&self) -> &ConfigLoadOptions {
        &self.options
    }

    /// The file `config init` writes to.
    pub fn target_path(&self) -> Result<PathBuf> {
        let options = &self.options;
        options
            .config_path
            .clone()
            .or_else(|| options.os_config_path.clone())
            .context("this system has no config directory; pass --config <PATH>")
    }
}

/// Prints results for people, or as JSON for scripts.
#[derive(Debug, Clone, Copy)]
pub struct Output {
    pub json: bool,
}

impl Output {
    pub fn emit<T: Serialize>(self, value: &T, human: impl FnOnce() -> String) -> Result<()> {
        if self.json {
            println!("{}", serde_json::to_string(value)?);
        } else {
            println!("{}", human());
        }
        Ok(())
    }
}

pub struct Context {
    pub config: DsotConfig,
    pub output: Output,
}

impl Context {
    /// Load configuration leniently and set up logging.
    pub fn load(sources: &ConfigSources, output: Output) -> Result<Self> {
        let ConfigLoadResult {
            config, warnings, ..
        } = sources.load_with_synced()?;
        for warning in warnings {
            eprintln!("warning: config: {warning}");
        }
        logging::init(LoggingOptions {
            level: config.log.level,
            file: config.log.file.as_deref(),
            console: true,
        })?;
        Ok(Self { config, output })
    }

    pub fn open_device(&self) -> Result<(DeviceIdentity, DsotStore)> {
        open_device(&self.config.data_dir).map_err(explain)
    }

    pub fn open_store(&self) -> Result<DsotStore> {
        Ok(self.open_device()?.1)
    }

    /// Open the library and bring this device online.
    pub async fn start_node(&self) -> Result<(DsotNode, SharedStore)> {
        let config = &self.config;
        if !config.network.enabled {
            bail!("networking is disabled; set `network.enabled = true` in the configuration");
        }
        let (identity, store) = self.open_device()?;
        let store = SharedStore::new(store);
        LocalStorage::new(store.clone(), identity.endpoint_id(), config)
            .prepare_default_volume()?;
        let node = DsotNode::start(&identity, store.clone(), config).await?;
        Ok((node, store))
    }
}

/// Say what to do about errors that a user can fix.
pub fn explain(error: DsotError) -> anyhow::Error {
    match error {
        DsotError::DataDirLocked { path } => anyhow::anyhow!(
            "another DSOT process (such as `dsot serve`) is using {}; \
             stop it or pass a different --data-dir",
            path.display()
        ),
        other => other.into(),
    }
}
