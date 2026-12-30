//! `/health` and `/auth`.

use axum::extract::{Path, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AppState;
use super::auth::{ApiTokenSummary, AuthError, AuthState, SESSION_SECONDS};
use super::error::{ApiError, ApiResult};
use super::extract::Body;
use super::guard::{SESSION_COOKIE, is_authenticated, session_token};

/// Routes that work without being logged in.
pub fn public() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/auth/setup", post(setup))
        .route("/auth/login", post(login))
}

pub fn private() -> Router<AppState> {
    Router::new()
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/tokens", get(list_tokens).post(create_token))
        .route("/auth/tokens/{id}", delete(revoke_token))
}

#[derive(Deserialize)]
struct Password {
    password: String,
}

#[derive(Deserialize)]
struct TokenName {
    name: String,
}

impl AppState {
    /// Use the authentication state, which reads and writes files.
    pub async fn with_auth<R: Send + 'static>(
        &self,
        action: impl FnOnce(&AuthState) -> Result<R, AuthError> + Send + 'static,
    ) -> Result<R, ApiError> {
        let auth = self.auth.clone();
        let result = tokio::task::spawn_blocking(move || action(&auth)).await;
        let result = result.map_err(|error| ApiError::internal(error.to_string()))?;
        Ok(result?)
    }

    /// Like [`Self::with_auth`], one at a time.
    async fn with_password<R: Send + 'static>(
        &self,
        action: impl FnOnce(&AuthState) -> Result<R, AuthError> + Send + 'static,
    ) -> Result<R, ApiError> {
        let turn = self.logins.acquire().await;
        let _turn = turn.map_err(|error| ApiError::internal(error.to_string()))?;
        self.with_auth(action).await
    }

    fn logged_in(&self, session: &str) -> Response {
        self.with_cookie(session, SESSION_SECONDS, &json!({ "authenticated": true }))
    }

    fn with_cookie(&self, value: &str, max_age: u64, body: &Value) -> Response {
        let secure = if self.secure_cookies { "; Secure" } else { "" };
        let cookie = format!(
            "{SESSION_COOKIE}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}"
        );
        ([(SET_COOKIE, cookie)], Json(body)).into_response()
    }
}

async fn health(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let setup_required = state.auth_required && state.with_auth(|a| a.is_setup_required()).await?;
    Ok(Json(json!({
        "status": "ok",
        "mode": "web",
        "cli_version": env!("CARGO_PKG_VERSION"),
        "core_version": dsot_core::CORE_VERSION,
        "device_name": state.app.config().device.name,
        "auth_required": state.auth_required,
        "setup_required": setup_required,
        "authenticated": is_authenticated(&state, &headers).await?,
    })))
}

async fn setup(
    State(state): State<AppState>,
    Body(Password { password }): Body<Password>,
) -> Result<Response, ApiError> {
    let session = state.with_password(move |auth| auth.setup_password(&password));
    Ok(state.logged_in(&session.await?))
}

async fn login(
    State(state): State<AppState>,
    Body(Password { password }): Body<Password>,
) -> Result<Response, ApiError> {
    let session = state
        .with_password(move |auth| auth.login(&password))
        .await?;
    match session {
        Some(session) => Ok(state.logged_in(&session)),
        None => Err(ApiError::unauthorized("wrong password")),
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(session) = session_token(&headers) {
        state.auth.revoke_session(&session);
    }
    state.with_cookie("", 0, &json!({ "authenticated": false }))
}

async fn me(State(state): State<AppState>) -> Json<Value> {
    Json(json!({ "authenticated": true, "auth_required": state.auth_required }))
}

async fn list_tokens(State(state): State<AppState>) -> ApiResult<Vec<ApiTokenSummary>> {
    Ok(Json(state.with_auth(AuthState::list_tokens).await?))
}

async fn create_token(
    State(state): State<AppState>,
    Body(TokenName { name }): Body<TokenName>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (summary, token) = state
        .with_auth(move |auth| auth.create_token(&name))
        .await?;
    let body = json!({
        "id": summary.id,
        "name": summary.name,
        "token": token,
        "created_at_ms": summary.created_at_ms,
    });
    Ok((StatusCode::CREATED, Json(body)))
}

async fn revoke_token(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Value> {
    if !state.with_auth(move |auth| auth.revoke_token(&id)).await? {
        return Err(ApiError::not_found("there is no such API token"));
    }
    Ok(Json(json!({ "revoked": true })))
}
