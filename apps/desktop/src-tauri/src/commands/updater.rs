//! New versions of the app, from the releases on GitHub.

use std::time::Duration;

use dsot_core::ErrorKind;
use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use super::{CommandResult, Desktop};
use crate::error::CommandError;

const RELEASES: &str = "https://github.com/Davidblkx/dsot/releases";
/// To find out if there is a new version, not to download it.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    /// If not, the user has to download the new version.
    pub can_install_in_place: bool,
    pub release_url: Option<String>,
}

#[tauri::command]
pub async fn check_for_update<R: Runtime>(app: AppHandle<R>) -> CommandResult<UpdateInfo> {
    let update = find_update(&app).await?;
    Ok(UpdateInfo {
        available: update.is_some(),
        current_version: app.package_info().version.to_string(),
        release_url: update.as_ref().map(|update| release_url(&update.version)),
        pub_date: update.as_ref().and_then(pub_date),
        version: update.as_ref().map(|update| update.version.clone()),
        notes: update.and_then(|update| update.body),
        can_install_in_place: can_install_in_place(),
    })
}

/// Replace the app with the newest version and start that.
#[tauri::command]
pub async fn install_update<R: Runtime>(
    app: AppHandle<R>,
    state: Desktop<'_>,
) -> CommandResult<()> {
    if !can_install_in_place() {
        return Err(CommandError::new(
            ErrorKind::InvalidInput,
            format!("This installation cannot update itself. Download the new version: {RELEASES}"),
        ));
    }
    let Some(update) = find_update(&app).await? else {
        return Err(CommandError::new(
            ErrorKind::Conflict,
            "This is already the newest version.",
        ));
    };
    log::info!("downloading version {}", update.version);
    // This also checks the signature.
    let installer = update.download(|_, _| {}, || {}).await;
    let installer = installer.map_err(|error| failed("download the update", &error))?;
    // The new version needs the library, and on Windows this process ends
    // during the installation. If that fails, the next command opens it again.
    state.close().await;
    let installed = update.install(installer);
    installed.map_err(|error| failed("install the update", &error))?;
    log::info!("restarting to use version {}", update.version);
    // Does not block this thread like `restart`: closing the app may need it.
    app.request_restart();
    Ok(())
}

async fn find_update<R: Runtime>(app: &AppHandle<R>) -> CommandResult<Option<Update>> {
    let updater = app.updater_builder().timeout(CHECK_TIMEOUT).build();
    let updater = updater.map_err(|error| failed("check for updates", &error))?;
    let update = updater.check().await;
    update.map_err(|error| failed("check for updates", &error))
}

fn failed(what: &str, error: &Error) -> CommandError {
    let (kind, reason) = match error {
        Error::ReleaseNotFound | Error::TargetNotFound(_) | Error::TargetsNotFound(_) => (
            ErrorKind::Upstream,
            "the newest release has no update for this computer. If it is new, its files may \
             still be on their way: try again later"
                .to_owned(),
        ),
        Error::Reqwest(_) | Error::Network(_) => (
            ErrorKind::Upstream,
            format!("no answer from GitHub ({error})"),
        ),
        Error::Minisign(_) | Error::SignedVersionMismatch { .. } | Error::MissingSignedVersion => (
            ErrorKind::Upstream,
            format!("its signature is not valid ({error})"),
        ),
        error => (ErrorKind::Internal, error.to_string()),
    };
    log::warn!("cannot {what}: {error}");
    CommandError::new(kind, format!("Cannot {what}: {reason}"))
}

/// As it was published, in RFC 3339.
fn pub_date(update: &Update) -> Option<String> {
    Some(update.raw_json.get("pub_date")?.as_str()?.to_owned())
}

fn release_url(version: &str) -> String {
    format!("{RELEASES}/tag/v{}", version.trim_start_matches('v'))
}

fn can_install_in_place() -> bool {
    // Programs started by another AppImage inherit its variable, and would
    // replace that file.
    let is_appimage = matches!(bundle_type(), Some(BundleType::AppImage))
        && std::env::var_os("APPIMAGE").is_some();
    can_install_on(std::env::consts::OS, is_appimage)
}

/// On Linux, only the package manager may replace the files of a package.
fn can_install_on(os: &str, is_appimage: bool) -> bool {
    match os {
        "macos" | "windows" => true,
        "linux" => is_appimage,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_of_linux_are_not_replaced() {
        for (os, is_appimage, expected) in [
            ("linux", true, true),
            ("linux", false, false),
            ("macos", false, true),
            ("windows", false, true),
            ("freebsd", true, false),
        ] {
            assert_eq!(can_install_on(os, is_appimage), expected, "{os}");
        }
    }

    #[test]
    fn a_version_has_a_page() {
        let page = "https://github.com/Davidblkx/dsot/releases/tag/v1.2.3";
        assert_eq!(release_url("1.2.3"), page);
        assert_eq!(release_url("v1.2.3"), page);
    }
}
