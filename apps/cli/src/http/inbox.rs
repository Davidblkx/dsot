//! `/inbox`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use dsot_core::app::InboxEntry;
use dsot_core::model::{EntityId, InboxItem, InboxKind, InboxStatus};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id, Params};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/inbox", get(list).post(create))
        .route("/inbox/{id}", delete(remove))
        .route("/inbox/{id}/resolve", post(resolve))
        .route("/inbox/{id}/fail", post(fail))
        .route("/inbox/{id}/reopen", post(reopen))
}

#[derive(Deserialize)]
struct Filter {
    status: Option<String>,
}

#[derive(Deserialize)]
struct NewItem {
    kind: Option<InboxKind>,
    content: String,
}

#[derive(Deserialize)]
struct Target {
    target_id: EntityId,
}

async fn list(
    State(state): State<AppState>,
    Params(filter): Params<Filter>,
) -> ApiResult<Vec<InboxEntry>> {
    let status = match filter.status.as_deref() {
        None | Some("" | "all") => None,
        Some(name) => match InboxStatus::from_str_lossless(name) {
            InboxStatus::Custom(_) => {
                let message = "expected the status pending, resolved, failed or all";
                return Err(ApiError::invalid(message));
            }
            status => Some(status),
        },
    };
    Ok(Json(state.app.inbox(status).await?))
}

async fn create(
    State(state): State<AppState>,
    Body(item): Body<NewItem>,
) -> Result<(StatusCode, Json<InboxEntry>), ApiError> {
    let kind = item.kind.unwrap_or(InboxKind::Note);
    let item = state.app.create_inbox_item(kind, &item.content).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

async fn resolve(
    State(state): State<AppState>,
    Id(id): Id,
    Body(Target { target_id }): Body<Target>,
) -> ApiResult<InboxEntry> {
    Ok(Json(state.app.resolve_inbox_item(id, target_id).await?))
}

async fn fail(State(state): State<AppState>, Id(id): Id) -> ApiResult<InboxEntry> {
    Ok(Json(state.app.fail_inbox_item(id).await?))
}

async fn reopen(State(state): State<AppState>, Id(id): Id) -> ApiResult<InboxEntry> {
    Ok(Json(state.app.reopen_inbox_item(id).await?))
}

async fn remove(State(state): State<AppState>, Id(id): Id) -> ApiResult<Value> {
    state.app.delete::<InboxItem>(id).await?;
    Ok(Json(json!({ "deleted": id })))
}
