//! `/devices` and `/sync`.

use axum::extract::{Path, State};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use dsot_core::app::{DeviceList, NetworkSyncReport, PairReport};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AppState;
use super::error::ApiResult;
use super::extract::Body;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/devices", get(list))
        .route("/devices/invite", post(invite))
        .route("/devices/pair", post(pair))
        .route("/devices/{id}", delete(unpair))
        .route("/sync", post(sync))
}

#[derive(Deserialize)]
struct Pair {
    ticket: String,
    /// Whether the library on this device may be replaced.
    #[serde(default)]
    replace: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Sync {
    /// Name or id of a device; the whole network if missing.
    target: Option<String>,
}

async fn list(State(state): State<AppState>) -> ApiResult<DeviceList> {
    Ok(Json(state.app.device_list().await?))
}

async fn invite(State(state): State<AppState>) -> ApiResult<Value> {
    Ok(Json(json!({ "ticket": state.app.invite().await? })))
}

async fn pair(
    State(state): State<AppState>,
    Body(Pair { ticket, replace }): Body<Pair>,
) -> ApiResult<PairReport> {
    Ok(Json(state.app.pair(&ticket, replace).await?))
}

async fn unpair(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Value> {
    let device = state.app.unpair(id).await?;
    Ok(Json(json!({ "removed": device })))
}

async fn sync(
    State(state): State<AppState>,
    Body(Sync { target }): Body<Sync>,
) -> ApiResult<NetworkSyncReport> {
    Ok(Json(state.app.sync(target).await?))
}
