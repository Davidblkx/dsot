use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use clap::Args;
use dsot_core::app::App;
use dsot_core::network::{DsotNode, NodeEvent};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::watch;

use super::device::{describe_stats, next_event};
use crate::context::{ConfigSources, Context, Output, explain};
use crate::http::auth::{AuthState, PASSWORD_VARIABLE, validate_bind_policy};
use crate::http::{AppState, build_router, serve_http};

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Also print a one-time ticket to pair another device.
    #[arg(long)]
    invite: bool,
    /// Also serve the HTTP API and web interface, as with `http.enabled`.
    #[arg(long)]
    http: bool,
    /// Address of the HTTP API instead of `http.bind`; implies --http.
    #[arg(long, value_name = "ADDR")]
    bind: Option<SocketAddr>,
    /// Let everybody who can reach this device control its library, if
    /// `http.auth_required` is false.
    #[arg(long)]
    allow_insecure_no_auth: bool,
}

pub async fn run(args: ServeArgs, sources: &ConfigSources, context: &Context) -> Result<()> {
    let config = &context.config;
    let with_http = args.http || args.bind.is_some() || config.http.enabled;
    // Fail before anything is opened or can be reached.
    let bind = match args.bind {
        Some(bind) => bind,
        None => config.http.bind.parse().context("invalid `http.bind`")?,
    };
    if with_http {
        validate_bind_policy(bind, config.http.auth_required, args.allow_insecure_no_auth)?;
    }

    let app = App::open(sources.options().clone()).map_err(explain)?;
    let node = if with_http && !config.network.enabled {
        log::info!("networking is disabled; only serving HTTP");
        None
    } else {
        Some(app.start_network().await?)
    };
    let result = serve(&args, with_http.then_some(bind), &app, node, context).await;
    app.stop_network().await?;
    result
}

/// Serve everything until asked to stop.
async fn serve(
    args: &ServeArgs,
    bind: Option<SocketAddr>,
    app: &App,
    node: Option<Arc<DsotNode>>,
    context: &Context,
) -> Result<()> {
    let shutdown = shutdown_signal()?;
    let output = context.output;
    let events = node.as_ref().map(|node| node.subscribe());
    if let Some(node) = &node {
        report_node(node, context)?;
        if args.invite {
            let ticket = node.invite().await?.encode()?;
            let report = json!({ "event": "invitation", "ticket": ticket });
            output.emit(&report, || format!("pairing ticket: {ticket}"))?;
        }
    }
    let (stop, stopped) = watch::channel(false);
    let server = match bind {
        Some(bind) => Some(start_http(bind, args, app, context, stopped).await?),
        None => None,
    };
    // Stopping the server must not be cut short, so wait for it afterwards.
    let mut server = std::pin::pin!(async {
        match server {
            Some(server) => server.await?,
            None => std::future::pending().await,
        }
    });
    let events = async {
        let Some(mut events) = events else {
            return std::future::pending().await;
        };
        loop {
            report_event(output, &next_event(&mut events).await?)?;
        }
    };
    tokio::select! {
        result = shutdown => {
            result?;
            if bind.is_some() {
                let _ = stop.send(true); // it may have stopped already
                server.await?;
            }
            Ok(())
        }
        result = events => result,
        result = &mut server => result,
    }
}

fn report_node(node: &DsotNode, context: &Context) -> Result<()> {
    let endpoint_id = node.endpoint_id().to_string();
    let addresses: Vec<_> = node.addr().ip_addrs().map(ToString::to_string).collect();
    let report = json!({
        "event": "listening",
        "endpoint_id": endpoint_id,
        "addresses": addresses,
    });
    context.output.emit(&report, || {
        format!(
            "listening as {} ({endpoint_id})\naddresses: {}\npress Ctrl+C to stop",
            context.config.device.name,
            addresses.join(", ")
        )
    })
}

async fn start_http(
    bind: SocketAddr,
    args: &ServeArgs,
    app: &App,
    context: &Context,
    stopped: watch::Receiver<bool>,
) -> Result<tokio::task::JoinHandle<Result<()>>> {
    let auth = AuthState::new(&context.config.data_dir);
    auth.bootstrap(std::env::var(PASSWORD_VARIABLE).ok().as_deref())
        .with_context(|| format!("cannot use {PASSWORD_VARIABLE}"))?;
    let setup_required = context.config.http.auth_required && auth.is_setup_required()?;
    let mut state = AppState::new(app.clone(), auth);
    state.local_only &= !args.allow_insecure_no_auth;

    let listener = TcpListener::bind(bind).await;
    let listener = listener.with_context(|| format!("cannot listen on {bind}"))?;
    let url = format!("http://{}", listener.local_addr()?);
    let report = json!({ "event": "http", "url": url, "setup_required": setup_required });
    context.output.emit(&report, || {
        let hint = if setup_required {
            "\nno password is set: whoever opens it first chooses one"
        } else {
            ""
        };
        format!("HTTP API and web interface: {url}{hint}")
    })?;
    Ok(tokio::spawn(serve_http(
        listener,
        build_router(state),
        stopped,
    )))
}

fn report_event(output: Output, event: &NodeEvent) -> Result<()> {
    match event {
        NodeEvent::Paired { device } => output
            .emit(&json!({ "event": "paired", "device": device }), || {
                format!("paired with {} ({})", device.name, device.endpoint_id)
            }),
        NodeEvent::SyncCompleted { peer, stats } => output.emit(
            &json!({ "event": "sync_completed", "peer": peer, "stats": stats }),
            || format!("synced with {peer}: {}", describe_stats(stats)),
        ),
        NodeEvent::SyncFailed { peer, error } => output.emit(
            &json!({ "event": "sync_failed", "peer": peer, "error": error }),
            || format!("sync with {peer} failed: {error}"),
        ),
        NodeEvent::PeerRejected { peer } => output
            .emit(&json!({ "event": "peer_rejected", "peer": peer }), || {
                format!("rejected unpaired device {peer}")
            }),
    }
}

/// Resolves on Ctrl+C, or SIGTERM on Unix.
/// Start to listen for requests to stop, which the result waits for. Until
/// then they end the process at once.
#[cfg(unix)]
pub fn shutdown_signal() -> Result<impl Future<Output = Result<()>>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
        Ok(())
    })
}

#[cfg(not(unix))]
pub fn shutdown_signal() -> Result<impl Future<Output = Result<()>>> {
    Ok(async { Ok(tokio::signal::ctrl_c().await?) })
}
