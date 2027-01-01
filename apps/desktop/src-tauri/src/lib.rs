//! The desktop app: the web interface in a window, with DSOT in the same
//! process.

mod commands;
mod error;
mod links;
mod playback;
mod state;

use dsot_core::config::ConfigLoadOptions;
use tauri::ipc::Invoke;
use tauri::{App, Manager, RunEvent, Runtime, WebviewWindowBuilder};

pub use state::DesktopState;

pub fn run() -> tauri::Result<()> {
    let state = DesktopState::new(ConfigLoadOptions::from_system());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .invoke_handler(handler())
        .setup(|app| Ok(open_windows(app)?))
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event {
                tauri::async_runtime::block_on(app.state::<DesktopState>().close());
            }
        });
    Ok(())
}

/// The windows of `tauri.conf.json`, whose links open in the browser.
fn open_windows<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app, config)?
            .on_new_window(|url, _| links::open_in_browser(&url))
            .build()?;
    }
    Ok(())
}

/// Every command of `apps/web/src/lib/client/tauri.ts`.
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    let (library, others) = (library_handler(), device_handler());
    move |invoke| {
        // A handler takes the call even if it does not know the command.
        let same = Invoke {
            message: invoke.message.clone(),
            resolver: invoke.resolver.clone(),
            acl: invoke.acl.clone(),
        };
        library(same) || others(invoke)
    }
}

/// What is in the library, and in the catalogs.
fn library_handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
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
        commands::artists::duplicate_artist_groups,
        commands::artists::merge_artists,
        commands::artists::enrich_artist,
        commands::artists::search_catalog_artists,
        commands::artists::lookup_catalog_artist,
        commands::albums::list_albums,
        commands::albums::update_release_group,
        commands::albums::set_album_composers,
        commands::albums::add_album_contributor,
        commands::albums::remove_album_contributor,
        commands::composers::list_composers,
        commands::composers::get_composer,
        commands::composers::create_composer,
        commands::composers::update_composer,
        commands::composers::delete_composer,
        commands::editions::edition_candidates,
        commands::editions::preview_virtual_edition,
        commands::editions::create_virtual_edition,
        commands::playlists::list_playlists,
        commands::playlists::get_playlist,
        commands::playlists::create_playlist,
        commands::playlists::update_playlist,
        commands::playlists::delete_playlist,
        commands::playlists::duplicate_playlist,
        commands::playlists::add_to_playlist,
        commands::playlists::add_release_to_playlist,
        commands::playlists::remove_playlist_item,
        commands::playlists::reorder_playlist_item,
        commands::queues::list_queues,
        commands::queues::active_queue,
        commands::queues::get_queue,
        commands::queues::start_queue,
        commands::queues::resume_queue,
        commands::queues::remove_queue_item,
        commands::queues::reorder_queue_item,
        commands::queues::shuffle_queue,
        commands::queues::set_queue_loop,
        commands::queues::set_active_queue_item,
        commands::queues::next_queue_item,
        commands::queues::previous_queue_item,
        commands::queues::sync_queue_to_playlist,
        commands::queues::save_queue_as_playlist,
        commands::queues::delete_queue,
        commands::queues::enqueue,
        commands::catalog::catalog_providers,
        commands::catalog::catalog_search,
        commands::catalog::catalog_import,
    ]
}

/// The app itself, and everything about this device.
fn device_handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::app::health,
        commands::app::open_remote_server,
        commands::app::get_config,
        commands::app::patch_config,
        commands::playback::playback_play,
        commands::playback::playback_play_recording,
        commands::playback::playback_play_queue_item,
        commands::playback::playback_next,
        commands::playback::playback_previous,
        commands::playback::playback_pause,
        commands::playback::playback_resume,
        commands::playback::playback_stop,
        commands::playback::playback_seek,
        commands::playback::playback_set_volume,
        commands::playback::playback_set_muted,
        commands::playback::playback_state,
        commands::tasks::list_tasks,
        commands::tasks::cancel_task,
        commands::tasks::clear_finished_tasks,
        commands::inbox::list_inbox,
        commands::inbox::create_inbox_item,
        commands::inbox::resolve_inbox_item,
        commands::inbox::fail_inbox_item,
        commands::inbox::reopen_inbox_item,
        commands::inbox::delete_inbox_item,
        commands::storage::storage_status,
        commands::storage::storage_scan,
        commands::storage::storage_organize,
        commands::storage::mirror_status,
        commands::storage::mirror_now,
        commands::storage::find_dangling_files,
        commands::storage::delete_dangling_files,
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
        commands::github::github_status,
        commands::github::create_github_issue,
        commands::updater::check_for_update,
        commands::updater::install_update,
    ]
}
