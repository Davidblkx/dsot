//! `/files`.

use axum::extract::{Request, State};
use axum::http::HeaderValue;
use axum::http::header::CACHE_CONTROL;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::app::{FileDetails, FileFilter, FileSummary, ImportRequest};
use dsot_core::files::importer::ImportReport;
use dsot_core::files::{CacheStatus, PruneReport};
use serde::Deserialize;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id, Params};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/files", get(list))
        .route("/files/import", post(import))
        .route("/files/cache", get(cache_status))
        .route("/files/cache/prune", post(cache_prune))
        .route("/files/{id}", get(show))
        .route("/files/{id}/stream", get(stream))
        .route("/files/{id}/pin", post(pin).delete(unpin))
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Pin {
    /// Download the file if it is not on this device.
    fetch: bool,
}

impl Default for Pin {
    fn default() -> Self {
        Self { fetch: true }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Prune {
    /// Instead of the configured size of the cache.
    max_bytes: Option<u64>,
}

async fn list(
    State(state): State<AppState>,
    Params(filter): Params<FileFilter>,
) -> ApiResult<Vec<FileSummary>> {
    Ok(Json(state.app.files(filter).await?))
}

async fn show(State(state): State<AppState>, Id(id): Id) -> ApiResult<FileDetails> {
    Ok(Json(state.app.file(id).await?))
}

async fn import(
    State(state): State<AppState>,
    Body(request): Body<ImportRequest>,
) -> ApiResult<ImportReport> {
    Ok(Json(state.app.import_directory(request).await?))
}

async fn pin(
    State(state): State<AppState>,
    Id(id): Id,
    Body(Pin { fetch }): Body<Pin>,
) -> ApiResult<FileDetails> {
    Ok(Json(state.app.pin_file(id, fetch).await?))
}

async fn unpin(State(state): State<AppState>, Id(id): Id) -> ApiResult<FileDetails> {
    Ok(Json(state.app.unpin_file(id).await?))
}

async fn cache_status(State(state): State<AppState>) -> ApiResult<CacheStatus> {
    Ok(Json(state.app.cache_status().await?))
}

async fn cache_prune(
    State(state): State<AppState>,
    Body(Prune { max_bytes }): Body<Prune>,
) -> ApiResult<PruneReport> {
    Ok(Json(state.app.cache_prune(max_bytes).await?))
}

/// The file itself, or the part that the `Range` header asks for. Gets it from
/// another device or the cloud first if necessary.
async fn stream(
    State(state): State<AppState>,
    Id(id): Id,
    request: Request,
) -> Result<Response, ApiError> {
    let prepared = state.app.prepare_playback(id).await?;
    let kind = prepared.track.mime_type.parse();
    let kind = kind.map_err(|_| ApiError::internal("the file has no valid type"))?;
    let served = ServeFile::new_with_mime(prepared.path, &kind);
    let Ok(mut response) = served.oneshot(request).await;
    let private = HeaderValue::from_static("private, max-age=3600");
    response.headers_mut().insert(CACHE_CONTROL, private);
    Ok(response.into_response())
}
