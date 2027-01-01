//! What follows from the configuration.

use std::sync::{Arc, PoisonError};

use iroh::EndpointId;

use super::App;
use crate::catalog::ProviderChain;
use crate::config::{ConfigLoadResult, DsotConfig};
use crate::files::LocalStorage;
use crate::model::SyncedSettings;
use crate::storage::SharedStore;

#[derive(Clone)]
pub(super) struct State {
    /// Used since the start. Some settings only change by a restart.
    pub started_with: Arc<DsotConfig>,
    /// The configuration of this device alone.
    pub local: Arc<ConfigLoadResult>,
    /// What `current` was made with.
    synced: Arc<SyncedSettings>,
    /// The configuration in use: `local` with `synced` on top.
    pub current: Arc<ConfigLoadResult>,
    pub storage: LocalStorage,
    pub catalogs: ProviderChain,
}

impl State {
    /// The catalogs are the configured ones if they are not given.
    pub fn new(
        store: &SharedStore,
        endpoint_id: EndpointId,
        local: ConfigLoadResult,
        synced: Arc<SyncedSettings>,
        catalogs: Option<ProviderChain>,
    ) -> Self {
        let current = local.with_synced(&synced);
        let config = &current.config;
        Self {
            started_with: Arc::new(config.clone()),
            local: Arc::new(local),
            synced,
            storage: LocalStorage::new(store.clone(), endpoint_id, config),
            catalogs: catalogs.unwrap_or_else(|| ProviderChain::from_config(config)),
            current: Arc::new(current),
        }
    }

    /// Does not change `storage`.
    fn update(&mut self, local: Arc<ConfigLoadResult>, synced: Arc<SyncedSettings>) {
        let current = local.with_synced(&synced);
        let (old, new) = (&self.current.config, &current.config);
        if (&old.catalog, &old.musicbrainz) != (&new.catalog, &new.musicbrainz) {
            self.catalogs = ProviderChain::from_config(new);
        }
        (self.local, self.synced) = (local, synced);
        self.current = Arc::new(current);
    }
}

impl App {
    /// Includes what another device changed a moment ago.
    pub(super) fn state(&self) -> State {
        let state = self.0.state.read().unwrap_or_else(PoisonError::into_inner);
        if Arc::ptr_eq(&state.synced, &self.0.synced.borrow()) {
            return state.clone();
        }
        drop(state);
        let mut state = self.0.state.write().unwrap_or_else(PoisonError::into_inner);
        let synced = self.0.synced.borrow().clone();
        if !Arc::ptr_eq(&state.synced, &synced) {
            let local = state.local.clone();
            state.update(local, synced);
        }
        state.clone()
    }

    /// Use another `config.toml` from now on.
    pub(super) fn use_local(&self, local: ConfigLoadResult) {
        let mut state = self.0.state.write().unwrap_or_else(PoisonError::into_inner);
        let synced = self.0.synced.borrow().clone();
        state.update(Arc::new(local), synced);
        let mut in_use = state.current.config.clone();
        in_use.data_dir.clone_from(&state.started_with.data_dir);
        let (store, endpoint_id) = (self.0.store.clone(), self.0.identity.endpoint_id());
        state.storage = LocalStorage::new(store, endpoint_id, &in_use);
    }

    /// The configuration as of now, which may be newer than what the network
    /// runs with.
    pub fn config(&self) -> DsotConfig {
        self.state().current.config.clone()
    }

    /// The configuration this application was started with.
    pub fn started_with(&self) -> Arc<DsotConfig> {
        self.state().started_with
    }
}
