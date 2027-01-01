//! The HTTP API and web interface of `dsot serve`.
//!
//! Handlers only translate between HTTP and [`App`].

mod albums;
mod artists;
pub mod auth;
mod auth_routes;
mod catalog;
mod composers;
mod config;
mod devices;
mod editions;
mod error;
mod extract;
mod files;
mod github;
mod guard;
mod inbox;
mod library;
mod playlists;
mod queues;
mod static_web;
mod storage;
mod tasks;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use axum::Router;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use dsot_core::app::App;
use tokio::net::TcpListener;
use tokio::sync::{Semaphore, watch};

use auth::AuthState;
use error::ApiError;

/// How long running requests can take once the server is asked to stop.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct AppState {
    pub app: App,
    pub auth: Arc<AuthState>,
    pub auth_required: bool,
    pub secure_cookies: bool,
    /// Only accept requests addressed to this machine, see [`guard`].
    pub local_only: bool,
    pub web_dir: PathBuf,
    /// Checking passwords needs a lot of memory on purpose.
    logins: Arc<Semaphore>,
}

impl AppState {
    pub fn new(app: App, auth: AuthState) -> Self {
        let config = app.started_with();
        Self {
            app,
            auth: Arc::new(auth),
            auth_required: config.http.auth_required,
            secure_cookies: config.http.secure_cookies,
            local_only: !config.http.auth_required,
            web_dir: config.http.resolved_web_dir(&config.data_dir),
            logins: Arc::new(Semaphore::new(1)),
        }
    }
}

pub fn build_router(state: AppState) -> Router {
    let private = Router::new()
        .merge(auth_routes::private())
        .merge(library::routes())
        .merge(artists::routes())
        .merge(albums::routes())
        .merge(composers::routes())
        .merge(editions::routes())
        .merge(playlists::routes())
        .merge(queues::routes())
        .merge(tasks::routes())
        .merge(catalog::routes())
        .merge(inbox::routes())
        .merge(storage::routes())
        .merge(files::routes())
        .merge(devices::routes())
        .merge(config::routes())
        .merge(github::routes())
        .route_layer(from_fn_with_state(state.clone(), guard::require_login));
    let api = private.merge(auth_routes::public());
    Router::new()
        .nest("/api/v1", api)
        .fallback(static_web::serve)
        .method_not_allowed_fallback(|| async {
            let status = StatusCode::METHOD_NOT_ALLOWED;
            ApiError::new(status, "method_not_allowed", "method not allowed")
        })
        .layer(from_fn_with_state(state.clone(), guard::require_local))
        .with_state(state)
}

/// Serve until `stop` changes.
pub async fn serve_http(
    listener: TcpListener,
    router: Router,
    mut stop: watch::Receiver<bool>,
) -> Result<()> {
    let mut stopped = stop.clone();
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        let _ = stop.changed().await; // an error also means to stop
    });
    tokio::select! {
        result = server.into_future() => Ok(result?),
        () = async {
            let _ = stopped.changed().await;
            tokio::time::sleep(SHUTDOWN_TIMEOUT).await;
        } => {
            log::warn!("stopped while requests were still running");
            Ok(())
        }
    }
}
