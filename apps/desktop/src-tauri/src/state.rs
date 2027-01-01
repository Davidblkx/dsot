use std::sync::Arc;

use dsot_core::Result;
use dsot_core::app::App;
use dsot_core::config::{ConfigLoadOptions, load};
use dsot_core::logging::{self, LoggingOptions};
use tokio::sync::Mutex;

use crate::playback::DesktopPlayback;

/// Opens the library with the first command that needs it. If that fails, the
/// window can say why, and try again.
pub struct DesktopState {
    sources: ConfigLoadOptions,
    app: Mutex<Option<App>>,
    pub playback: Arc<DesktopPlayback>,
}

impl DesktopState {
    pub fn new(sources: ConfigLoadOptions) -> Self {
        Self {
            sources,
            app: Mutex::default(),
            playback: Arc::default(),
        }
    }

    pub async fn app(&self) -> Result<App> {
        let mut opened = self.app.lock().await;
        if let Some(app) = &*opened {
            return Ok(app.clone());
        }
        let config = load(&self.sources)?.config;
        logging::init(LoggingOptions {
            level: config.log.level,
            file: config.log.file.as_deref(),
            console: true,
        })?;
        let app = App::open(self.sources.clone())?;
        if config.network.enabled
            && let Err(error) = app.start_network().await
        {
            // The library can be used without other devices.
            log::warn!("cannot connect to other devices: {error}");
        }
        *opened = Some(app.clone());
        Ok(app)
    }

    pub async fn close(&self) {
        if let Err(error) = self.playback.stop().await {
            log::warn!("cannot stop the music: {error}");
        }
        let app = self.app.lock().await.take();
        if let Some(app) = app
            && let Err(error) = app.stop_network().await
        {
            log::warn!("cannot disconnect from other devices: {error}");
        }
    }
}
