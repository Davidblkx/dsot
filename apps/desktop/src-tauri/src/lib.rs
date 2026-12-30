//! The desktop app: the web interface in a window, with DSOT in the same
//! process.

mod commands;
mod error;
mod state;

use dsot_core::config::ConfigLoadOptions;
use tauri::ipc::Invoke;
use tauri::{Manager, RunEvent, Runtime};

pub use state::DesktopState;

pub fn run() -> tauri::Result<()> {
    let state = DesktopState::new(ConfigLoadOptions::from_system());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(handler())
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event {
                tauri::async_runtime::block_on(app.state::<DesktopState>().close());
            }
        });
    Ok(())
}

/// Every command of `apps/web/src/lib/client/tauri.ts`.
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::app::health,
        commands::app::open_remote_server,
        commands::app::get_config,
        commands::app::patch_config,
        commands::library::search,
        commands::library::list_artists,
        commands::library::get_artist,
        commands::library::create_artist,
        commands::library::update_artist,
        commands::library::add_artist_alias,
        commands::library::delete_artist,
        commands::library::list_release_groups,
        commands::library::get_release_group,
        commands::library::create_release_group,
        commands::library::delete_release_group,
        commands::library::list_releases,
        commands::library::get_release,
        commands::library::create_release,
        commands::library::delete_release,
        commands::library::list_recordings,
        commands::library::get_recording,
        commands::library::create_recording,
        commands::library::delete_recording,
        commands::library::list_tracks,
        commands::library::create_track,
        commands::library::delete_track,
        commands::catalog::catalog_providers,
        commands::catalog::catalog_search,
        commands::catalog::catalog_import,
        commands::inbox::list_inbox,
        commands::inbox::create_inbox_item,
        commands::inbox::resolve_inbox_item,
        commands::inbox::fail_inbox_item,
        commands::inbox::reopen_inbox_item,
        commands::inbox::delete_inbox_item,
        commands::storage::storage_status,
        commands::storage::storage_scan,
        commands::storage::storage_organize,
        commands::storage::import_directory,
        commands::storage::list_files,
        commands::storage::get_file,
        commands::storage::pin_file,
        commands::storage::unpin_file,
        commands::storage::cache_stats,
        commands::storage::cache_prune,
        commands::devices::list_devices,
        commands::devices::create_invite,
        commands::devices::pair_device,
        commands::devices::unpair_device,
        commands::devices::sync_now,
    ]
}
