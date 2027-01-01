//! Other editions of a release, played from its files.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::app::{
    CreateVirtualEditionRequest, EditionCandidatesReport, ReleaseDetails, VirtualEditionPreview,
};
use serde::Deserialize;

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/releases/{id}/edition-candidates", get(candidates))
        .route("/releases/{id}/virtual-edition/preview", post(preview))
        .route("/releases/{id}/virtual-edition", post(create))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogRef {
    provider: String,
    external_id: String,
}

async fn candidates(
    State(state): State<AppState>,
    Id(id): Id,
) -> ApiResult<EditionCandidatesReport> {
    Ok(Json(state.app.edition_candidates(id).await?))
}

async fn preview(
    State(state): State<AppState>,
    Id(id): Id,
    Body(chosen): Body<CatalogRef>,
) -> ApiResult<VirtualEditionPreview> {
    let (provider, external_id) = (&chosen.provider, &chosen.external_id);
    let preview = state.app.preview_virtual_edition(id, provider, external_id);
    Ok(Json(preview.await?))
}

async fn create(
    State(state): State<AppState>,
    Id(id): Id,
    Body(request): Body<CreateVirtualEditionRequest>,
) -> Result<(StatusCode, Json<ReleaseDetails>), ApiError> {
    let release = state.app.create_virtual_edition(id, request).await?;
    Ok((StatusCode::CREATED, Json(release)))
}
