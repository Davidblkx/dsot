use std::sync::atomic::{AtomicU32, Ordering};

use dsot_core::ErrorKind;
use dsot_core::app::{ConfigChange, ConfigView};
use dsot_core::config::ConfigPatch;
use serde::Serialize;
use tauri::{AppHandle, Runtime, WebviewUrl, WebviewWindowBuilder};
use url::Url;

use super::{CommandResult, Desktop};
use crate::error::CommandError;
use crate::links;

#[derive(Serialize)]
pub struct Health {
    status: &'static str,
    mode: &'static str,
    core_version: &'static str,
    device_name: String,
    auth_required: bool,
    setup_required: bool,
    authenticated: bool,
}

#[tauri::command]
pub async fn health(state: Desktop<'_>) -> CommandResult<Health> {
    let device = state.app().await?.config().device;
    Ok(Health {
        status: "ok",
        mode: "desktop",
        core_version: dsot_core::CORE_VERSION,
        device_name: device.name,
        auth_required: false,
        setup_required: false,
        authenticated: true,
    })
}

#[tauri::command]
pub async fn get_config(state: Desktop<'_>) -> CommandResult<ConfigView> {
    Ok(state.app().await?.config_view())
}

#[tauri::command]
pub async fn patch_config(state: Desktop<'_>, patch: ConfigPatch) -> CommandResult<ConfigChange> {
    Ok(state.app().await?.patch_config(patch).await?)
}

/// Show the interface of a server in a window of its own, which cannot use
/// any command.
#[tauri::command]
pub async fn open_remote_server<R: Runtime>(app: AppHandle<R>, url: String) -> CommandResult<()> {
    static OPENED: AtomicU32 = AtomicU32::new(0);
    let url = parse_server(&url)?;
    let label = format!("remote-{}", OPENED.fetch_add(1, Ordering::Relaxed));
    let title = format!("DSOT on {}", url.host_str().unwrap_or_default());
    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(url))
        .title(title)
        .inner_size(1180.0, 780.0)
        .on_new_window(|url, _| links::open_in_browser(&url))
        .build()?;
    Ok(())
}

fn parse_server(url: &str) -> CommandResult<Url> {
    match Url::parse(url.trim()) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(url),
        _ => Err(CommandError::new(
            ErrorKind::InvalidInput,
            "expected an address like http://nas:8080",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_server;

    #[test]
    fn only_web_addresses_are_opened() {
        assert!(parse_server(" http://nas:8080 ").is_ok());
        for url in ["", "nas:8080", "file:///etc/passwd", "javascript:alert(1)"] {
            assert!(parse_server(url).is_err(), "{url}");
        }
    }
}
