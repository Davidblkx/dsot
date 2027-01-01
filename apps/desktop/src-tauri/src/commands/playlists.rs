use dsot_core::app::{PlaylistDetails, PlaylistInput, PlaylistPatch, PlaylistSummary};
use dsot_core::model::{EntityId, Playlist};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn list_playlists(state: Desktop<'_>) -> CommandResult<Vec<PlaylistSummary>> {
    let app = state.app().await?;
    Ok(app.list_playlists().await?)
}

#[tauri::command]
pub async fn get_playlist(state: Desktop<'_>, id: EntityId) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.playlist(id).await?)
}

#[tauri::command]
pub async fn create_playlist(
    state: Desktop<'_>,
    input: PlaylistInput,
) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.create_playlist(input).await?)
}

#[tauri::command]
pub async fn update_playlist(
    state: Desktop<'_>,
    id: EntityId,
    patch: PlaylistPatch,
) -> CommandResult<Playlist> {
    let app = state.app().await?;
    Ok(app.update_playlist(id, patch).await?)
}

#[tauri::command]
pub async fn delete_playlist(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    let app = state.app().await?;
    Ok(app.delete_playlist(id).await?)
}

#[tauri::command]
pub async fn duplicate_playlist(
    state: Desktop<'_>,
    id: EntityId,
    name: Option<String>,
) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.duplicate_playlist(id, name).await?)
}

#[tauri::command]
pub async fn add_to_playlist(
    state: Desktop<'_>,
    id: EntityId,
    recording_ids: Vec<EntityId>,
) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.add_to_playlist(id, recording_ids).await?)
}

#[tauri::command]
pub async fn add_release_to_playlist(
    state: Desktop<'_>,
    id: EntityId,
    release_id: EntityId,
) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.add_release_to_playlist(id, release_id).await?)
}

#[tauri::command]
pub async fn remove_playlist_item(
    state: Desktop<'_>,
    id: EntityId,
    item_id: EntityId,
) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.remove_playlist_item(id, item_id).await?)
}

#[tauri::command]
pub async fn reorder_playlist_item(
    state: Desktop<'_>,
    id: EntityId,
    item_id: EntityId,
    new_index: usize,
) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.reorder_playlist_item(id, item_id, new_index).await?)
}
