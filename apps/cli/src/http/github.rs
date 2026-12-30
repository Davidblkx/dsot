//! `/github`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::github::{CreateGitHubIssueRequest, CreatedGitHubIssue, GitHubStatus};

use super::AppState;
use super::error::ApiError;
use super::extract::Body;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/github/status", get(status))
        .route("/github/issues", post(create))
}

async fn status(State(state): State<AppState>) -> Json<GitHubStatus> {
    Json(state.app.github_status())
}

async fn create(
    State(state): State<AppState>,
    Body(request): Body<CreateGitHubIssueRequest>,
) -> Result<(StatusCode, Json<CreatedGitHubIssue>), ApiError> {
    let created = state.app.create_github_issue(request).await?;
    Ok((StatusCode::CREATED, Json(created)))
}
