//! Reading and changing the configuration while running.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

use serde::Serialize;

use super::auto_sync::AutoSyncSettings;
use super::{App, State, aborted};
use crate::catalog::ProviderChain;
use crate::config::{ConfigEditor, ConfigLoadResult, ConfigPatch, ConfigWarning, DsotConfig};
use crate::error::Result;
use crate::files::LocalStorage;

/// The configuration without its secrets.
#[derive(Debug, Clone, Serialize)]
pub struct ConfigView {
    pub config: DsotConfig,
    pub warnings: Vec<ConfigWarning>,
    /// The file that changes are written to.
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
        let ConfigLoadResult { config, warnings } = (*state.current).clone();
        let path = ConfigEditor::new(&self.0.sources).path();
        ConfigView {
            config,
            warnings,
            config_path: path.map(PathBuf::from),
        }
    }

    /// Change `config.toml`. Storages, mirroring, catalogs, GitHub and
    /// automatic syncs are changed right away.
    pub async fn patch_config(&self, patch: ConfigPatch) -> Result<ConfigChange> {
        let _editing = self.0.editing.lock().await;
        let sources = self.0.sources.clone();
        let edit = move || ConfigEditor::new(&sources).apply(&patch);
        let loaded = tokio::task::spawn_blocking(edit).await.map_err(aborted)??;

        let mut state = self.state();
        let old = std::mem::replace(&mut state.current, Arc::new(loaded));
        let (old, new) = (&old.config, &state.current.config);
        if (&old.catalog, &old.musicbrainz) != (&new.catalog, &new.musicbrainz) {
            state.catalogs = ProviderChain::from_config(new);
        }
        let auto_sync = AutoSyncSettings::from(&new.network);
        let mut in_use = new.clone();
        in_use.data_dir.clone_from(&state.started_with.data_dir);
        let endpoint_id = self.0.identity.endpoint_id();
        state.storage = LocalStorage::new(self.0.store.clone(), endpoint_id, &in_use);

        let mirrors_differently = old.storage != new.storage;
        let is_online = self.node().await.is_some();
        let renamed = (old.device.name != new.device.name).then(|| new.device.name.clone());
        let change = ConfigChange {
            view: self.view(&state),
            restart_required: needs_restart(&state.started_with, new, is_online),
        };
        *self.0.state.write().unwrap_or_else(PoisonError::into_inner) = state;
        if mirrors_differently {
            self.0.mirror.restart();
        }
        if let Some(new_name) = renamed {
            if let Some(node) = self.node().await {
                node.set_device_name(&new_name);
            }
            let own = endpoint_id.to_string();
            self.0
                .store
                .with_async(move |store| store.library().sync_own_device_name(&own, &new_name))
                .await?;
        }
        self.0.auto_sync.send_if_modified(|current| {
            let is_new = *current != auto_sync;
            *current = auto_sync;
            is_new
        });
        Ok(change)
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
