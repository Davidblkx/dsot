//! Lists and edits albums: `/albums` and `/release-groups/{id}`.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use dsot_core::app::{AlbumSummary, ReleaseGroupPatch};
use dsot_core::model::{Artist, Composer, EntityId, ReleaseGroup};
use serde::Deserialize;

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/albums", get(list))
        .route("/release-groups/{id}", patch(update))
        .route("/release-groups/{id}/composers", put(set_composers))
        .route("/release-groups/{id}/contributors", post(add_contributor))
        .route(
            "/release-groups/{id}/contributors/{artist_id}",
            delete(remove_contributor),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ComposerIds {
    composer_ids: Vec<EntityId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtistId {
    artist_id: EntityId,
}

async fn list(State(state): State<AppState>) -> ApiResult<Vec<AlbumSummary>> {
    Ok(Json(state.app.list_albums().await?))
}

async fn update(
    State(state): State<AppState>,
    Id(id): Id,
    Body(patch): Body<ReleaseGroupPatch>,
) -> ApiResult<ReleaseGroup> {
    Ok(Json(state.app.update_release_group(id, patch).await?))
}

async fn set_composers(
    State(state): State<AppState>,
    Id(id): Id,
    Body(ids): Body<ComposerIds>,
) -> ApiResult<Vec<Composer>> {
    let composers = state.app.set_album_composers(id, ids.composer_ids);
    Ok(Json(composers.await?))
}

async fn add_contributor(
    State(state): State<AppState>,
    Id(id): Id,
    Body(ArtistId { artist_id }): Body<ArtistId>,
) -> Result<(StatusCode, Json<Vec<Artist>>), ApiError> {
    let contributors = state.app.add_album_contributor(id, artist_id).await?;
    Ok((StatusCode::CREATED, Json(contributors)))
}

async fn remove_contributor(
    State(state): State<AppState>,
    Path((id, artist)): Path<(String, String)>,
) -> ApiResult<Vec<Artist>> {
    let (id, artist) = (id.parse()?, artist.parse()?);
    Ok(Json(state.app.remove_album_contributor(id, artist).await?))
}
