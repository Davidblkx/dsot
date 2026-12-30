use std::net::SocketAddr;

use anyhow::{Result, bail};
use clap::Args;
use dsot_core::model::PairedDevice;
use dsot_core::network::{DsotNode, EndpointAddr, NetworkSyncReport, SyncOutcome};
use dsot_core::storage::SharedStore;
use serde_json::json;

use super::device::describe_stats;
use crate::context::Context;

#[derive(Debug, Args)]
pub struct SyncArgs {
    /// Name, endpoint id or entry id of a device; the whole network if omitted.
    target: Option<String>,
    /// Known address of the device, for networks without address lookup.
    #[arg(long, value_name = "IP:PORT", requires = "target")]
    addr: Vec<SocketAddr>,
}

pub async fn run(args: SyncArgs, context: &Context) -> Result<()> {
    let (node, store) = context.start_node().await?;
    let result = sync_all(&args, context, &node, &store).await;
    node.shutdown().await?;
    result
}

async fn sync_all(
    args: &SyncArgs,
    context: &Context,
    node: &DsotNode,
    store: &SharedStore,
) -> Result<()> {
    let report = match &args.target {
        Some(target) => {
            let own = node.endpoint_id().to_string();
            let device = store.with(|store| store.library().find_peer(&own, target))?;
            let addr = peer_addr(&device, &args.addr)?;
            let mut report = NetworkSyncReport::default();
            report.add(node.sync_device(device, Some(addr)).await?);
            report
        }
        None => node.sync_network(None).await?,
    };
    if report.outcomes.is_empty() {
        bail!("no paired devices; run `dsot device invite` on one device to add another");
    }
    for SyncOutcome {
        device,
        stats,
        error,
    } in &report.outcomes
    {
        if let Some(stats) = stats {
            let line = json!({
                "device": device.name,
                "endpoint_id": device.endpoint_id,
                "converged": true,
                "stats": stats,
            });
            let describe = || format!("{}: {}", device.name, describe_stats(stats));
            context.output.emit(&line, describe)?;
        }
        if let Some(error) = error {
            eprintln!("error: {}: {error}", device.name);
        }
    }
    if report.peers_unreachable > 0 {
        bail!(
            "sync failed with {} of {} device(s)",
            report.peers_unreachable,
            report.outcomes.len()
        );
    }
    Ok(())
}

/// How to reach a device, with any addresses known in advance.
pub fn peer_addr(device: &PairedDevice, addrs: &[SocketAddr]) -> Result<EndpointAddr> {
    let addr = device.endpoint_addr()?;
    Ok(addrs.iter().fold(addr, |addr, ip| addr.with_ip_addr(*ip)))
}
