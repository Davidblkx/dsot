//! `/tasks`: what the server is doing.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::app::TaskInfo;
use serde_json::{Value, json};

use super::AppState;
use super::error::{ApiError, ApiResult};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/tasks", get(list))
        .route("/tasks/clear", post(clear))
        .route("/tasks/{id}/cancel", post(cancel))
}

async fn list(State(state): State<AppState>) -> Json<Vec<TaskInfo>> {
    Json(state.app.tasks())
}

async fn clear(State(state): State<AppState>) -> Json<Value> {
    Json(json!({ "cleared": state.app.clear_finished_tasks() }))
}

async fn cancel(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Value> {
    let id = id.parse();
    let id = id.map_err(|_| ApiError::invalid("the id of a task is a number"))?;
    Ok(Json(json!({ "cancelled": state.app.cancel_task(id) })))
}
