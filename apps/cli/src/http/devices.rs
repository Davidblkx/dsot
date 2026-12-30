//! `/devices` and `/sync`.

use axum::extract::{Path, State};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use dsot_core::app::{DeviceInfo, PairReport, SyncOutcome};
use dsot_core::model::PairedDevice;
use serde::{Deserialize, Serialize};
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

#[derive(Serialize)]
struct Devices {
    this: DeviceInfo,
    paired: Vec<PairedDevice>,
}

#[derive(Deserialize)]
struct Ticket {
    ticket: String,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Sync {
    /// Name or id of a device; all of them if missing.
    target: Option<String>,
}

async fn list(State(state): State<AppState>) -> ApiResult<Devices> {
    Ok(Json(Devices {
        this: state.app.device_info().await?,
        paired: state.app.devices().await?,
    }))
}

async fn invite(State(state): State<AppState>) -> ApiResult<Value> {
    Ok(Json(json!({ "ticket": state.app.invite().await? })))
}

async fn pair(
    State(state): State<AppState>,
    Body(Ticket { ticket }): Body<Ticket>,
) -> ApiResult<PairReport> {
    Ok(Json(state.app.pair(&ticket).await?))
}

async fn unpair(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Value> {
    let device = state.app.unpair(id).await?;
    Ok(Json(json!({ "removed": device })))
}

async fn sync(
    State(state): State<AppState>,
    Body(Sync { target }): Body<Sync>,
) -> ApiResult<Vec<SyncOutcome>> {
    Ok(Json(state.app.sync(target).await?))
}
