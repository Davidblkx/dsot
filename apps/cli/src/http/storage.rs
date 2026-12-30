//! `/storage`.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::app::{MirrorReport, MirrorStatus, OrganizeOutcome, OrganizeRequest, ScanRequest};
use dsot_core::files::{
    DanglingFileRef, DanglingFilesReport, DeleteDanglingReport, ScanReport, StorageStatus,
};
use serde::Deserialize;

use super::AppState;
use super::error::ApiResult;
use super::extract::{Body, Params};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/storage/status", get(status))
        .route("/storage/scan", post(scan))
        .route("/storage/organize", post(organize))
        .route("/storage/mirror", post(mirror))
        .route("/storage/mirror/status", get(mirror_status))
        .route("/storage/dangling", get(find_dangling))
        .route("/storage/dangling/delete", post(delete_dangling))
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Dangling {
    /// Name of a managed local volume; all of them if missing.
    volume: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Mirror {
    /// Name of a managed storage; all with `auto_mirror` if missing.
    volume: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteDangling {
    files: Vec<DanglingFileRef>,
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

async fn mirror_status(State(state): State<AppState>) -> ApiResult<MirrorStatus> {
    Ok(Json(state.app.mirror_status().await?))
}

async fn mirror(
    State(state): State<AppState>,
    Body(Mirror { volume }): Body<Mirror>,
) -> ApiResult<MirrorReport> {
    Ok(Json(state.app.mirror_now(volume).await?))
}

async fn find_dangling(
    State(state): State<AppState>,
    Params(Dangling { volume }): Params<Dangling>,
) -> ApiResult<DanglingFilesReport> {
    Ok(Json(state.app.find_dangling_files(volume).await?))
}

async fn delete_dangling(
    State(state): State<AppState>,
    Body(DeleteDangling { files }): Body<DeleteDangling>,
) -> ApiResult<DeleteDanglingReport> {
    Ok(Json(state.app.delete_dangling_files(files).await?))
}
