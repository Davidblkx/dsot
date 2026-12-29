use anyhow::Result;
use clap::Args;
use dsot_core::network::NodeEvent;
use serde_json::json;

use super::device::{describe_stats, next_event};
use crate::context::{Context, Output};

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Also print a one-time ticket to pair another device.
    #[arg(long)]
    invite: bool,
}

pub async fn run(args: ServeArgs, context: &Context) -> Result<()> {
    let (node, _store) = context.start_node().await?;
    let mut events = node.subscribe();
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
    })?;
    if args.invite {
        let ticket = node.invite().await?.encode()?;
        let report = json!({ "event": "invitation", "ticket": ticket });
        context
            .output
            .emit(&report, || format!("pairing ticket: {ticket}"))?;
    }

    let result = tokio::select! {
        result = shutdown_signal() => result,
        result = async {
            loop {
                report_event(context.output, &next_event(&mut events).await?)?;
            }
        } => result,
    };
    node.shutdown().await?;
    result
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
pub async fn shutdown_signal() -> Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result?,
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await?;
    Ok(())
}
