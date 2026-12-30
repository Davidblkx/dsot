//! `/config`.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use dsot_core::app::{ConfigChange, ConfigView};
use dsot_core::config::ConfigPatch;

use super::AppState;
use super::error::ApiResult;
use super::extract::Body;

pub fn routes() -> Router<AppState> {
    Router::new().route("/config", get(show).patch(change))
}

async fn show(State(state): State<AppState>) -> Json<ConfigView> {
    Json(state.app.config_view())
}

async fn change(
    State(state): State<AppState>,
    Body(patch): Body<ConfigPatch>,
) -> ApiResult<ConfigChange> {
    Ok(Json(state.app.patch_config(patch).await?))
}
