//! The web interface: files of a folder. They are public, as they are needed
//! to log in.

use axum::extract::{Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
    X_FRAME_OPTIONS,
};
use axum::http::{HeaderValue, Method, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

use super::AppState;
use super::error::ApiError;

/// Files whose name changes with their content.
const ASSETS: &str = "/assets/";
const POLICY: &str = "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; \
                      object-src 'none'; base-uri 'self'; frame-ancestors 'none'";
const NOT_INSTALLED: &str = "<!doctype html><meta charset=\"utf-8\"><title>DSOT</title>\
    <h1>DSOT HTTP API is running</h1>\
    <p>The web interface is not installed. Run <code>dsot web install</code>.</p>";

pub async fn serve(State(state): State<AppState>, request: Request) -> Result<Response, ApiError> {
    let path = request.uri().path().to_string();
    if path == "/api" || path.starts_with("/api/") {
        return Err(ApiError::not_found(format!("there is no {path}")));
    }
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        let status = StatusCode::METHOD_NOT_ALLOWED;
        let message = "method not allowed";
        return Err(ApiError::new(status, "method_not_allowed", message));
    }
    let index = state.web_dir.join("index.html");
    if !tokio::fs::try_exists(&index).await.unwrap_or(false) {
        return Ok(Html(NOT_INSTALLED).into_response());
    }
    let files = ServeDir::new(&state.web_dir);
    let is_asset = path.starts_with(ASSETS);
    let mut response = if is_asset {
        files.oneshot(request).await.into_response()
    } else {
        // Pages like /artists/… only exist in the browser.
        let files = files.fallback(ServeFile::new(index));
        files.oneshot(request).await.into_response()
    };
    if is_asset && response.status() == StatusCode::NOT_FOUND {
        return Err(ApiError::not_found(format!("there is no {path}")));
    }
    let headers = response.headers_mut();
    let caching = if is_asset {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    for (name, value) in [
        (CACHE_CONTROL, caching),
        (CONTENT_SECURITY_POLICY, POLICY),
        (REFERRER_POLICY, "same-origin"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (X_FRAME_OPTIONS, "DENY"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    Ok(response)
}
