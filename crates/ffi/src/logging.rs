use std::path::PathBuf;

use dsot_core::logging::{LoggingOptions, build_dispatch, install};

use crate::error::{FfiError, Result};

/// Log to the system log of the device and optionally to a file. Only the
/// first call in a process has an effect.
#[uniffi::export]
pub fn init_logging(level: String, file_path: Option<String>) -> Result<()> {
    let file = file_path.map(PathBuf::from);
    let dispatch = build_dispatch(LoggingOptions {
        level: level.parse().map_err(FfiError::invalid)?,
        file: file.as_deref(),
        console: cfg!(not(target_os = "android")),
    })?;
    #[cfg(target_os = "android")]
    let dispatch = dispatch.chain(crate::android::system_log());
    install(dispatch);
    Ok(())
}
