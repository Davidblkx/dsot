use dsot_core::model::EntityId;
use dsot_core::playback::AudioEngine;

use super::{CommandResult, Desktop};
use crate::playback::{DesktopSnapshot, QueuePosition, Wanted};

/// Returns once it plays, or another command came in between. Problems are
/// part of the state.
#[tauri::command]
pub async fn playback_play(
    state: Desktop<'_>,
    asset_id: EntityId,
) -> CommandResult<DesktopSnapshot> {
    let app = state.app().await?;
    Ok(state.playback.play(&app, Wanted::Asset(asset_id)).await?)
}

#[tauri::command]
pub async fn playback_play_recording(
    state: Desktop<'_>,
    recording_id: EntityId,
) -> CommandResult<DesktopSnapshot> {
    let app = state.app().await?;
    let wanted = Wanted::Recording(recording_id);
    Ok(state.playback.play(&app, wanted).await?)
}

/// Play an item, and then the ones after it.
#[tauri::command]
pub async fn playback_play_queue_item(
    state: Desktop<'_>,
    queue_id: EntityId,
    item_id: EntityId,
) -> CommandResult<DesktopSnapshot> {
    let app = state.app().await?;
    let position = QueuePosition { queue_id, item_id };
    Ok(state.playback.play_queue_item(&app, position).await?)
}

/// Skip to the next item of the queue that plays, or else of the active one.
#[tauri::command]
pub async fn playback_next(state: Desktop<'_>) -> CommandResult<DesktopSnapshot> {
    let app = state.app().await?;
    Ok(state.playback.skip(&app, true).await?)
}

#[tauri::command]
pub async fn playback_previous(state: Desktop<'_>) -> CommandResult<DesktopSnapshot> {
    let app = state.app().await?;
    Ok(state.playback.skip(&app, false).await?)
}

#[tauri::command]
pub async fn playback_pause(state: Desktop<'_>) -> CommandResult<DesktopSnapshot> {
    Ok(state.playback.change(AudioEngine::pause).await?)
}

#[tauri::command]
pub async fn playback_resume(state: Desktop<'_>) -> CommandResult<DesktopSnapshot> {
    Ok(state.playback.change(AudioEngine::resume).await?)
}

#[tauri::command]
pub async fn playback_stop(state: Desktop<'_>) -> CommandResult<DesktopSnapshot> {
    Ok(state.playback.stop().await?)
}

#[tauri::command]
pub async fn playback_seek(state: Desktop<'_>, position_ms: u64) -> CommandResult<DesktopSnapshot> {
    let seek = move |engine: &AudioEngine| engine.seek(position_ms);
    Ok(state.playback.change(seek).await?)
}

/// From 0 to 1.
#[tauri::command]
pub async fn playback_set_volume(
    state: Desktop<'_>,
    volume: f32,
) -> CommandResult<DesktopSnapshot> {
    let set = move |engine: &AudioEngine| engine.set_volume(volume);
    Ok(state.playback.change(set).await?)
}

#[tauri::command]
pub async fn playback_set_muted(state: Desktop<'_>, muted: bool) -> CommandResult<DesktopSnapshot> {
    let set = move |engine: &AudioEngine| engine.set_muted(muted);
    Ok(state.playback.change(set).await?)
}

#[tauri::command]
pub async fn playback_state(state: Desktop<'_>) -> CommandResult<DesktopSnapshot> {
    Ok(state.playback.snapshot())
}
