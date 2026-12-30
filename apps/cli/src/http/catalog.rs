//! `/catalog`.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::app::{CatalogSearchReport, CatalogSearchRequest};
use dsot_core::catalog::{ImportedRelease, ProviderStatus};
use serde::Deserialize;

use super::AppState;
use super::error::ApiResult;
use super::extract::{Body, Params};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/catalog/providers", get(providers))
        .route("/catalog/search", get(search))
        .route("/catalog/import", post(import))
}

#[derive(Deserialize)]
struct ReleaseRef {
    release_ref: String,
}

async fn providers(State(state): State<AppState>) -> Json<Vec<ProviderStatus>> {
    Json(state.app.catalog_providers())
}

async fn search(
    State(state): State<AppState>,
    Params(request): Params<CatalogSearchRequest>,
) -> ApiResult<CatalogSearchReport> {
    Ok(Json(state.app.catalog_search(request).await?))
}

async fn import(
    State(state): State<AppState>,
    Body(ReleaseRef { release_ref }): Body<ReleaseRef>,
) -> ApiResult<ImportedRelease> {
    Ok(Json(state.app.catalog_import(&release_ref).await?))
}
