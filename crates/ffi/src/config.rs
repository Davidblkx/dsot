use dsot_core::config::ConfigPatch;

use crate::app::DsotApp;
use crate::error::{FfiError, Result};

#[uniffi::export]
impl DsotApp {
    /// `{"config": …, "warnings": […], "synced_keys": […],
    /// "env_overridden_keys": […], "config_path": …}` like the HTTP API.
    /// Secrets are `***`.
    pub fn get_config_json(&self) -> Result<String> {
        serde_json::to_string(&self.app.config_view()).map_err(FfiError::internal)
    }

    /// Change settings that all devices share in the library, and the others in
    /// `config.toml`, which keeps its comments. Leave out what stays the
    /// same, and use `null` to remove a setting. Returns the same as
    /// [`Self::get_config_json`] with `restart_required`.
    pub fn patch_config_json(&self, patch_json: String) -> Result<String> {
        let patch: ConfigPatch = serde_json::from_str(&patch_json).map_err(FfiError::invalid)?;
        let change = self.run(self.app.patch_config(patch))?;
        serde_json::to_string(&change).map_err(FfiError::internal)
    }
}
