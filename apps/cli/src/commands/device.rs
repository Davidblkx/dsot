use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use clap::Subcommand;
use dsot_core::model::PairedDevice;
use dsot_core::network::{DsotNode, NodeEvent, PairingTicket};
use dsot_core::storage::LibraryService;
use dsot_core::sync::SyncStats;
use serde_json::json;
use tokio::sync::broadcast::{Receiver, error::RecvError};
use tokio::time::{Instant, timeout, timeout_at};

use super::{fields, print_list, serve::shutdown_signal};
use crate::context::Context;

/// Time for a newly paired device to complete its first sync.
const FIRST_SYNC_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Subcommand)]
pub enum DeviceCommand {
    /// Show the identity of this device.
    Info,
    /// List paired devices.
    List,
    /// Print a one-time ticket and wait for another device to use it.
    Invite {
        /// Give up after this many seconds.
        #[arg(long, default_value_t = 300)]
        timeout_secs: u64,
    },
    /// Join the library of the device that printed the ticket.
    Pair { ticket: PairingTicket },
    /// Revoke the access of a paired device.
    Remove {
        /// Name, endpoint id or entry id.
        target: String,
    },
}

pub async fn run(command: DeviceCommand, context: &Context) -> Result<()> {
    match command {
        DeviceCommand::Info => info(context),
        DeviceCommand::List => list(context),
        DeviceCommand::Invite { timeout_secs } => {
            invite(context, Duration::from_secs(timeout_secs)).await
        }
        DeviceCommand::Pair { ticket } => pair(context, &ticket).await,
        DeviceCommand::Remove { target } => remove(context, &target),
    }
}

/// Paired devices without this one (which other devices register) and without
/// repeated entries for the same endpoint.
pub fn peers(library: &LibraryService<'_>, own_endpoint: &str) -> Result<Vec<PairedDevice>> {
    Ok(distinct_peers(library.list()?, own_endpoint))
}

fn distinct_peers(devices: Vec<PairedDevice>, own_endpoint: &str) -> Vec<PairedDevice> {
    let mut peers: Vec<PairedDevice> = Vec::new();
    for device in devices {
        let known = peers.iter().any(|p| p.endpoint_id == device.endpoint_id);
        if device.endpoint_id != own_endpoint && !known {
            peers.push(device);
        }
    }
    peers
}

/// The single peer matching `target`.
pub fn find_peer(
    library: &LibraryService<'_>,
    own_endpoint: &str,
    target: &str,
) -> Result<PairedDevice> {
    let mut found = distinct_peers(library.find_devices(target)?, own_endpoint);
    if found.len() > 1 {
        bail!("several devices are named \"{target}\"; use the endpoint id");
    }
    found
        .pop()
        .with_context(|| format!("no paired device matches \"{target}\""))
}

pub fn describe_stats(stats: &SyncStats) -> String {
    format!(
        "{} cells sent, {} received; both devices are now identical",
        stats.cells_sent, stats.cells_received
    )
}

fn info(context: &Context) -> Result<()> {
    let (identity, store) = context.open_device()?;
    let name = &context.config.device.name;
    let endpoint_id = identity.endpoint_id().to_string();
    let report = json!({
        "name": name,
        "library_id": store.library_id(),
        "endpoint_id": endpoint_id,
        "node_id": store.node_id(),
    });
    context.output.emit(&report, || {
        fields(&[
            ("Name", Some(name.clone())),
            ("Library", Some(store.library_id().to_string())),
            ("Endpoint", Some(endpoint_id.clone())),
            ("Node", Some(store.node_id().to_string())),
        ])
    })
}

fn list(context: &Context) -> Result<()> {
    let (identity, mut store) = context.open_device()?;
    let devices = peers(&store.library(), &identity.endpoint_id().to_string())?;
    print_list(context, &devices, |device| {
        let seen = device
            .last_seen_ms
            .and_then(|ms| u64::try_from(ms).ok())
            .map_or_else(|| "never synced from here".to_string(), describe_age);
        format!("{}  {} ({seen})", device.endpoint_id, device.name)
    })
}

fn describe_age(last_seen_ms: u64) -> String {
    let seen = std::time::UNIX_EPOCH + Duration::from_millis(last_seen_ms);
    let minutes = seen.elapsed().map_or(0, |age| age.as_secs() / 60);
    match minutes {
        0 => "seen just now".to_string(),
        1..60 => format!("seen {minutes} min ago"),
        60..2880 => format!("seen {} h ago", minutes / 60),
        _ => format!("seen {} days ago", minutes / 1440),
    }
}

async fn invite(context: &Context, limit: Duration) -> Result<()> {
    let (node, _store) = context.start_node().await?;
    let mut events = node.subscribe();
    let ticket = node.invite().await?.encode()?;
    context.output.emit(&json!({ "ticket": ticket }), || {
        format!("On the other device, run:\n\n  dsot device pair {ticket}\n\nWaiting…")
    })?;

    let result = tokio::select! {
        result = host_pairing(context, &node, &mut events, limit) => result,
        result = shutdown_signal() => result,
    };
    node.shutdown().await?;
    result
}

async fn host_pairing(
    context: &Context,
    node: &DsotNode,
    events: &mut Receiver<NodeEvent>,
    limit: Duration,
) -> Result<()> {
    let paired = timeout(limit, async {
        loop {
            if let NodeEvent::Paired { device } = next_event(events).await? {
                return Ok::<_, anyhow::Error>(device);
            }
        }
    });
    let Ok(device) = paired.await else {
        node.cancel_invitation();
        return context.output.emit(&json!({ "paired": null }), || {
            "the invitation expired".to_string()
        });
    };
    let device = device?;
    let stats = wait_for_sync(events, &device).await?;
    let report = json!({ "paired": device, "sync": stats });
    context.output.emit(&report, || {
        format!("paired with {}: {}", device.name, describe_stats(&stats))
    })
}

/// Wait for a successful sync; the other device may retry after a failure.
async fn wait_for_sync(
    events: &mut Receiver<NodeEvent>,
    device: &PairedDevice,
) -> Result<SyncStats> {
    let deadline = Instant::now() + FIRST_SYNC_TIMEOUT;
    loop {
        let event = timeout_at(deadline, next_event(events))
            .await
            .with_context(|| format!("paired with {}, but it did not sync", device.name))??;
        match event {
            NodeEvent::SyncCompleted { peer, stats } if peer == device.endpoint_id => {
                return Ok(stats);
            }
            NodeEvent::SyncFailed { peer, error } if peer == device.endpoint_id => {
                eprintln!("warning: sync with {} failed: {error}", device.name);
            }
            _ => {}
        }
    }
}

pub async fn next_event(events: &mut Receiver<NodeEvent>) -> Result<NodeEvent> {
    loop {
        match events.recv().await {
            Ok(event) => return Ok(event),
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => bail!("the network node stopped"),
        }
    }
}

async fn pair(context: &Context, ticket: &PairingTicket) -> Result<()> {
    let (node, store) = context.start_node().await?;
    let result = async {
        let host = node.pair(ticket).await?;
        let stats = node
            .sync_with(ticket.endpoint_addr())
            .await
            .with_context(|| {
                format!(
                    "paired with {}, but the first sync failed; run `dsot sync`",
                    host.name
                )
            })?;
        store.with(|store| store.library().touch_device(&host.endpoint_id))?;
        let report = json!({ "paired": host, "sync": stats });
        context.output.emit(&report, || {
            format!("paired with {}: {}", host.name, describe_stats(&stats))
        })
    }
    .await;
    node.shutdown().await?;
    result
}

fn remove(context: &Context, target: &str) -> Result<()> {
    let (identity, mut store) = context.open_device()?;
    let mut library = store.library();
    let device = find_peer(&library, &identity.endpoint_id().to_string(), target)?;
    library.remove_device(&device.endpoint_id)?;
    context
        .output
        .emit(&json!({ "removed": device.endpoint_id }), || {
            format!(
                "removed {}; other devices will reject it after their next sync",
                device.name
            )
        })
}
