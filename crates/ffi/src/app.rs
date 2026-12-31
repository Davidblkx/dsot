use std::path::PathBuf;
use std::sync::Arc;

use dsot_core::app::App;
use dsot_core::config::ConfigLoadOptions;
use dsot_core::model::EntityId;
use tokio::runtime::{Builder, Runtime};

use crate::error::{FfiError, Result};
use crate::playback::Preparing;

/// Enough for a phone; long work runs on threads of its own.
const WORKER_THREADS: usize = 2;

/// Version of DSOT inside the app.
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The library of this device. Only one can be open per data folder.
#[derive(uniffi::Object)]
pub struct DsotApp {
    pub(crate) app: App,
    pub(crate) preparing: Preparing,
    runtime: Runtime,
}

impl DsotApp {
    pub(crate) fn run<R>(&self, action: impl Future<Output = dsot_core::Result<R>>) -> Result<R> {
        Ok(self.runtime.block_on(action)?)
    }
}

pub(crate) fn parse_id(id: &str) -> Result<EntityId> {
    Ok(id.parse()?)
}

#[uniffi::export]
impl DsotApp {
    /// Open or create a library. `config_path` is created with the first
    /// setting that is changed. `device_name` is used until one is set.
    #[uniffi::constructor]
    pub fn open(
        data_dir: String,
        config_path: Option<String>,
        device_name: Option<String>,
    ) -> Result<Arc<Self>> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(WORKER_THREADS)
            .thread_name("dsot")
            .enable_all()
            .build()
            .map_err(FfiError::internal)?;
        let app = App::open(ConfigLoadOptions {
            data_dir: Some(data_dir.into()),
            os_config_path: config_path.map(PathBuf::from),
            hostname: device_name,
            ..ConfigLoadOptions::default()
        })?;
        Ok(Arc::new(Self {
            app,
            preparing: Preparing::default(),
            runtime,
        }))
    }

    /// Connect to paired devices, unless connected already. Fails if the
    /// configuration does not allow it.
    pub fn start_network(&self) -> Result<()> {
        self.run(self.app.start_network()).map(drop)
    }

    pub fn stop_network(&self) -> Result<()> {
        self.run(self.app.stop_network())
    }
}
