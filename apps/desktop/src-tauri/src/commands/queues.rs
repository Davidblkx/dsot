use dsot_core::app::{
    PlaylistDetails, QueueDetails, QueueItemDetails, QueueStep, QueueSummary, StartQueueRequest,
};
use dsot_core::model::{EntityId, LoopMode};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn list_queues(state: Desktop<'_>) -> CommandResult<Vec<QueueSummary>> {
    let app = state.app().await?;
    Ok(app.list_queues().await?)
}

/// The queue that this device uses.
#[tauri::command]
pub async fn active_queue(state: Desktop<'_>) -> CommandResult<Option<QueueDetails>> {
    let app = state.app().await?;
    Ok(app.active_queue().await?)
}

#[tauri::command]
pub async fn get_queue(state: Desktop<'_>, id: EntityId) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.queue(id).await?)
}

#[tauri::command]
pub async fn start_queue(
    state: Desktop<'_>,
    request: StartQueueRequest,
) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.start_queue(request).await?)
}

#[tauri::command]
pub async fn resume_queue(state: Desktop<'_>, id: EntityId) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.resume_queue(id).await?)
}

#[tauri::command]
pub async fn remove_queue_item(
    state: Desktop<'_>,
    id: EntityId,
    item_id: EntityId,
) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.remove_queue_item(id, item_id).await?)
}

#[tauri::command]
pub async fn reorder_queue_item(
    state: Desktop<'_>,
    id: EntityId,
    item_id: EntityId,
    new_index: usize,
) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.reorder_queue_item(id, item_id, new_index).await?)
}

#[tauri::command]
pub async fn shuffle_queue(state: Desktop<'_>, id: EntityId) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.shuffle_queue(id).await?)
}

#[tauri::command]
pub async fn set_queue_loop(
    state: Desktop<'_>,
    id: EntityId,
    mode: LoopMode,
) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.set_queue_loop(id, mode).await?)
}

#[tauri::command]
pub async fn set_active_queue_item(
    state: Desktop<'_>,
    id: EntityId,
    item_id: EntityId,
) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.set_active_queue_item(id, item_id).await?)
}

#[tauri::command]
pub async fn next_queue_item(
    state: Desktop<'_>,
    id: EntityId,
    step: QueueStep,
) -> CommandResult<Option<QueueItemDetails>> {
    let app = state.app().await?;
    Ok(app.next_queue_item(id, step).await?)
}

#[tauri::command]
pub async fn previous_queue_item(
    state: Desktop<'_>,
    id: EntityId,
    step: QueueStep,
) -> CommandResult<Option<QueueItemDetails>> {
    let app = state.app().await?;
    Ok(app.previous_queue_item(id, step).await?)
}

#[tauri::command]
pub async fn sync_queue_to_playlist(
    state: Desktop<'_>,
    id: EntityId,
    playlist_id: EntityId,
) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(app.sync_queue_to_playlist(id, playlist_id).await?)
}

#[tauri::command]
pub async fn save_queue_as_playlist(
    state: Desktop<'_>,
    id: EntityId,
    name: String,
) -> CommandResult<PlaylistDetails> {
    let app = state.app().await?;
    Ok(app.save_queue_as_playlist(id, name).await?)
}

#[tauri::command]
pub async fn delete_queue(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    let app = state.app().await?;
    Ok(app.delete_queue(id).await?)
}

/// Play recordings after the current one if they are `next`, or after all
/// others.
#[tauri::command]
pub async fn enqueue(
    state: Desktop<'_>,
    recording_ids: Vec<EntityId>,
    next: bool,
) -> CommandResult<QueueDetails> {
    let app = state.app().await?;
    Ok(if next {
        app.enqueue_next(recording_ids).await?
    } else {
        app.enqueue_end(recording_ids).await?
    })
}
