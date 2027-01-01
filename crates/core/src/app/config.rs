//! Reading and changing the configuration while running.

use std::path::PathBuf;

use serde::Serialize;

use super::auto_sync::AutoSyncSettings;
use super::state::State;
use super::{App, aborted};
use crate::config::{ConfigEditor, ConfigLoadResult, ConfigPatch, ConfigWarning, DsotConfig};
use crate::error::Result;

/// The configuration without its secrets.
#[derive(Debug, Clone, Serialize)]
pub struct ConfigView {
    pub config: DsotConfig,
    pub warnings: Vec<ConfigWarning>,
    /// Settings that the devices share at the moment.
    pub synced_keys: Vec<String>,
    /// Shared settings that the environment of this device has its own value
    /// for.
    pub env_overridden_keys: Vec<String>,
    /// The file that changes of the other settings are written to.
    pub config_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConfigChange {
    #[serde(flatten)]
    pub view: ConfigView,
    /// Some settings differ from those in use since the start.
    pub restart_required: bool,
}

impl App {
    pub fn config_view(&self) -> ConfigView {
        self.view(&self.state())
    }

    fn view(&self, state: &State) -> ConfigView {
        let ConfigLoadResult {
            config,
            warnings,
            synced_keys,
            env_overridden_keys,
        } = (*state.current).clone();
        let path = ConfigEditor::new(&self.0.sources).path();
        ConfigView {
            config,
            warnings,
            synced_keys,
            env_overridden_keys,
            config_path: path.map(PathBuf::from),
        }
    }

    /// Settings that the devices share go to the library, and the others to
    /// `config.toml`. Nothing is changed if a value is not valid. Storages,
    /// mirroring, automatic syncs and all shared settings are used right away.
    pub async fn patch_config(&self, mut patch: ConfigPatch) -> Result<ConfigChange> {
        let _editing = self.0.editing.lock().await;
        let shared = patch.take_synced()?;
        if patch != ConfigPatch::default() {
            self.patch_file(patch).await?;
        }
        if !shared.0.is_empty() {
            self.library(move |library| library.put_settings(&shared))
                .await?;
        }
        let is_online = self.node().await.is_some();
        let state = self.state();
        Ok(ConfigChange {
            view: self.view(&state),
            restart_required: needs_restart(&state.started_with, &state.current.config, is_online),
        })
    }

    async fn patch_file(&self, patch: ConfigPatch) -> Result<()> {
        let sources = self.0.sources.clone();
        let edit = move || ConfigEditor::new(&sources).apply(&patch);
        let local = tokio::task::spawn_blocking(edit).await.map_err(aborted)??;
        let old = self.config();
        self.use_local(local);
        let new = self.config();

        if old.storage != new.storage {
            self.0.mirror.restart();
        }
        let auto_sync = AutoSyncSettings::from(&new.network);
        self.0.auto_sync.send_if_modified(|current| {
            let is_new = *current != auto_sync;
            *current = auto_sync;
            is_new
        });
        if old.device.name != new.device.name {
            self.rename_device(new.device.name).await?;
        }
        Ok(())
    }

    async fn rename_device(&self, name: String) -> Result<()> {
        if let Some(node) = self.node().await {
            node.set_device_name(&name);
        }
        let own = self.0.identity.endpoint_id().to_string();
        self.library(move |library| library.sync_own_device_name(&own, &name))
            .await?;
        Ok(())
    }
}

fn needs_restart(old: &DsotConfig, new: &DsotConfig, is_online: bool) -> bool {
    old.data_dir != new.data_dir
        || old.device != new.device
        || old.log != new.log
        || !old.network.is_same_node(&new.network)
        || old.http != new.http
        // The network offers the files of the volumes it was started with.
        || (is_online && !old.storage.has_same_storages(&new.storage))
}
