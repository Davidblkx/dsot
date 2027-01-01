//! `/playlists`.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use dsot_core::app::{PlaylistDetails, PlaylistInput, PlaylistPatch, PlaylistSummary};
use dsot_core::model::{EntityId, Playlist};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/playlists", get(list).post(create))
        .route("/playlists/{id}", get(show).patch(update).delete(remove))
        .route("/playlists/{id}/duplicate", post(duplicate))
        .route("/playlists/{id}/items", post(add))
        .route("/playlists/{id}/items/{item_id}", delete(remove_item))
        .route("/playlists/{id}/reorder", post(reorder))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Copy {
    name: Option<String>,
}

/// Recordings, or everything on a release.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Addition {
    #[serde(default)]
    recording_ids: Vec<EntityId>,
    release_id: Option<EntityId>,
}

/// Where an item goes in a playlist or queue.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub item_id: EntityId,
    pub new_index: usize,
}

async fn list(State(state): State<AppState>) -> ApiResult<Vec<PlaylistSummary>> {
    Ok(Json(state.app.list_playlists().await?))
}

async fn create(
    State(state): State<AppState>,
    Body(input): Body<PlaylistInput>,
) -> Result<(StatusCode, Json<PlaylistDetails>), ApiError> {
    let playlist = state.app.create_playlist(input).await?;
    Ok((StatusCode::CREATED, Json(playlist)))
}

async fn show(State(state): State<AppState>, Id(id): Id) -> ApiResult<PlaylistDetails> {
    Ok(Json(state.app.playlist(id).await?))
}

async fn update(
    State(state): State<AppState>,
    Id(id): Id,
    Body(patch): Body<PlaylistPatch>,
) -> ApiResult<Playlist> {
    Ok(Json(state.app.update_playlist(id, patch).await?))
}

async fn remove(State(state): State<AppState>, Id(id): Id) -> ApiResult<Value> {
    state.app.delete_playlist(id).await?;
    Ok(Json(json!({ "deleted": id })))
}

async fn duplicate(
    State(state): State<AppState>,
    Id(id): Id,
    Body(copy): Body<Copy>,
) -> Result<(StatusCode, Json<PlaylistDetails>), ApiError> {
    let playlist = state.app.duplicate_playlist(id, copy.name).await?;
    Ok((StatusCode::CREATED, Json(playlist)))
}

async fn add(
    State(state): State<AppState>,
    Id(id): Id,
    Body(addition): Body<Addition>,
) -> ApiResult<PlaylistDetails> {
    let Addition {
        recording_ids,
        release_id,
    } = addition;
    let changed = match release_id {
        Some(release) if recording_ids.is_empty() => {
            state.app.add_release_to_playlist(id, release).await?
        }
        None if !recording_ids.is_empty() => state.app.add_to_playlist(id, recording_ids).await?,
        _ => {
            let message = "expected either `recording_ids` or `release_id`";
            return Err(ApiError::invalid(message.to_string()));
        }
    };
    Ok(Json(changed))
}

async fn remove_item(
    State(state): State<AppState>,
    Path((id, item)): Path<(String, String)>,
) -> ApiResult<PlaylistDetails> {
    let (id, item) = (id.parse()?, item.parse()?);
    Ok(Json(state.app.remove_playlist_item(id, item).await?))
}

async fn reorder(
    State(state): State<AppState>,
    Id(id): Id,
    Body(Move { item_id, new_index }): Body<Move>,
) -> ApiResult<PlaylistDetails> {
    let changed = state.app.reorder_playlist_item(id, item_id, new_index);
    Ok(Json(changed.await?))
}
