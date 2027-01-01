//! `/composers`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use dsot_core::app::{ComposerDetails, ComposerInput, ComposerPatch, ComposerSummary};
use dsot_core::model::Composer;
use serde_json::{Value, json};

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/composers", get(list).post(create))
        .route("/composers/{id}", get(show).patch(update).delete(remove))
}

async fn list(State(state): State<AppState>) -> ApiResult<Vec<ComposerSummary>> {
    Ok(Json(state.app.list_composers().await?))
}

async fn create(
    State(state): State<AppState>,
    Body(input): Body<ComposerInput>,
) -> Result<(StatusCode, Json<Composer>), ApiError> {
    let composer = state.app.create_composer(input).await?;
    Ok((StatusCode::CREATED, Json(composer)))
}

async fn show(State(state): State<AppState>, Id(id): Id) -> ApiResult<ComposerDetails> {
    Ok(Json(state.app.composer(id).await?))
}

async fn update(
    State(state): State<AppState>,
    Id(id): Id,
    Body(patch): Body<ComposerPatch>,
) -> ApiResult<Composer> {
    Ok(Json(state.app.update_composer(id, patch).await?))
}

async fn remove(State(state): State<AppState>, Id(id): Id) -> ApiResult<Value> {
    state.app.delete_composer(id).await?;
    Ok(Json(json!({ "deleted": id })))
}
