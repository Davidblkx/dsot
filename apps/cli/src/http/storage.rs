//! `/storage`.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::app::{OrganizeOutcome, OrganizeRequest, ScanRequest};
use dsot_core::files::{ScanReport, StorageStatus};

use super::AppState;
use super::error::ApiResult;
use super::extract::Body;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/storage/status", get(status))
        .route("/storage/scan", post(scan))
        .route("/storage/organize", post(organize))
}

async fn status(State(state): State<AppState>) -> ApiResult<Vec<StorageStatus>> {
    Ok(Json(state.app.storage_status().await?))
}

async fn scan(
    State(state): State<AppState>,
    Body(request): Body<ScanRequest>,
) -> ApiResult<ScanReport> {
    Ok(Json(state.app.scan(request).await?))
}

async fn organize(
    State(state): State<AppState>,
    Body(request): Body<OrganizeRequest>,
) -> ApiResult<OrganizeOutcome> {
    Ok(Json(state.app.organize(request).await?))
}
