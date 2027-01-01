//! `/queues`. Here, "this device" is the server: `active` is what was started
//! or resumed through its API.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use dsot_core::app::{
    PlaylistDetails, QueueDetails, QueueItemDetails, QueueStep, QueueSummary, StartQueueRequest,
};
use dsot_core::model::{EntityId, LoopMode};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id};
use super::playlists::Move;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/queues", get(list))
        .route("/queues/active", get(active))
        .route("/queues/start", post(start))
        .route("/queues/enqueue", post(enqueue))
        .route("/queues/{id}", get(show).delete(remove))
        .route("/queues/{id}/resume", post(resume))
        .route("/queues/{id}/shuffle", post(shuffle))
        .route("/queues/{id}/loop", put(set_loop))
        .route("/queues/{id}/sync-playlist", post(sync_playlist))
        .route("/queues/{id}/save-playlist", post(save_playlist))
        .route("/queues/{id}/active-item", put(set_active_item))
        .route("/queues/{id}/next", post(next))
        .route("/queues/{id}/previous", post(previous))
        .route("/queues/{id}/items/{item_id}", delete(remove_item))
        .route("/queues/{id}/reorder", post(reorder))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Enqueue {
    recording_ids: Vec<EntityId>,
    /// Directly after the current one instead of at the end.
    #[serde(default)]
    next: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Loop {
    mode: LoopMode,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaylistId {
    playlist_id: EntityId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemId {
    item_id: EntityId,
}

async fn list(State(state): State<AppState>) -> ApiResult<Vec<QueueSummary>> {
    Ok(Json(state.app.list_queues().await?))
}

/// `null` if there is none.
async fn active(State(state): State<AppState>) -> ApiResult<Option<QueueDetails>> {
    Ok(Json(state.app.active_queue().await?))
}

async fn start(
    State(state): State<AppState>,
    Body(request): Body<StartQueueRequest>,
) -> Result<(StatusCode, Json<QueueDetails>), ApiError> {
    let queue = state.app.start_queue(request).await?;
    Ok((StatusCode::CREATED, Json(queue)))
}

async fn enqueue(
    State(state): State<AppState>,
    Body(Enqueue {
        recording_ids,
        next,
    }): Body<Enqueue>,
) -> ApiResult<QueueDetails> {
    let queue = if next {
        state.app.enqueue_next(recording_ids).await?
    } else {
        state.app.enqueue_end(recording_ids).await?
    };
    Ok(Json(queue))
}

async fn show(State(state): State<AppState>, Id(id): Id) -> ApiResult<QueueDetails> {
    Ok(Json(state.app.queue(id).await?))
}

async fn remove(State(state): State<AppState>, Id(id): Id) -> ApiResult<Value> {
    state.app.delete_queue(id).await?;
    Ok(Json(json!({ "deleted": id })))
}

async fn resume(State(state): State<AppState>, Id(id): Id) -> ApiResult<QueueDetails> {
    Ok(Json(state.app.resume_queue(id).await?))
}

async fn shuffle(State(state): State<AppState>, Id(id): Id) -> ApiResult<QueueDetails> {
    Ok(Json(state.app.shuffle_queue(id).await?))
}

async fn set_loop(
    State(state): State<AppState>,
    Id(id): Id,
    Body(Loop { mode }): Body<Loop>,
) -> ApiResult<QueueDetails> {
    Ok(Json(state.app.set_queue_loop(id, mode).await?))
}

async fn sync_playlist(
    State(state): State<AppState>,
    Id(id): Id,
    Body(PlaylistId { playlist_id }): Body<PlaylistId>,
) -> ApiResult<QueueDetails> {
    let synced = state.app.sync_queue_to_playlist(id, playlist_id);
    Ok(Json(synced.await?))
}

async fn save_playlist(
    State(state): State<AppState>,
    Id(id): Id,
    Body(Name { name }): Body<Name>,
) -> Result<(StatusCode, Json<PlaylistDetails>), ApiError> {
    let playlist = state.app.save_queue_as_playlist(id, name).await?;
    Ok((StatusCode::CREATED, Json(playlist)))
}

async fn set_active_item(
    State(state): State<AppState>,
    Id(id): Id,
    Body(ItemId { item_id }): Body<ItemId>,
) -> ApiResult<QueueDetails> {
    Ok(Json(state.app.set_active_queue_item(id, item_id).await?))
}

/// `null` at the end.
async fn next(
    State(state): State<AppState>,
    Id(id): Id,
    Body(step): Body<QueueStep>,
) -> ApiResult<Option<QueueItemDetails>> {
    Ok(Json(state.app.next_queue_item(id, step).await?))
}

async fn previous(
    State(state): State<AppState>,
    Id(id): Id,
    Body(step): Body<QueueStep>,
) -> ApiResult<Option<QueueItemDetails>> {
    Ok(Json(state.app.previous_queue_item(id, step).await?))
}

async fn remove_item(
    State(state): State<AppState>,
    Path((id, item)): Path<(String, String)>,
) -> ApiResult<QueueDetails> {
    let (id, item) = (id.parse()?, item.parse()?);
    Ok(Json(state.app.remove_queue_item(id, item).await?))
}

async fn reorder(
    State(state): State<AppState>,
    Id(id): Id,
    Body(Move { item_id, new_index }): Body<Move>,
) -> ApiResult<QueueDetails> {
    let changed = state.app.reorder_queue_item(id, item_id, new_index);
    Ok(Json(changed.await?))
}
