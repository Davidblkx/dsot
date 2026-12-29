use std::net::SocketAddr;

use anyhow::{Context as _, Result, bail};
use clap::Args;
use dsot_core::model::PairedDevice;
use dsot_core::network::{DsotNode, EndpointAddr, EndpointId};
use dsot_core::storage::SharedStore;
use dsot_core::sync::SyncStats;
use serde_json::json;

use super::device::{describe_stats, find_peer, peers};
use crate::context::Context;

#[derive(Debug, Args)]
pub struct SyncArgs {
    /// Name, endpoint id or entry id of a device; all devices if omitted.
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
    let own = node.endpoint_id().to_string();
    let targets = store.with(|store| {
        let library = store.library();
        Ok(match &args.target {
            Some(target) => find_peer(&library, &own, target).map(|peer| vec![peer]),
            None => peers(&library, &own),
        })
    })??;
    if targets.is_empty() {
        bail!("no paired devices; run `dsot device invite` on one device to add another");
    }

    let mut failures = 0;
    for device in &targets {
        match sync_one(node, store, device, &args.addr).await {
            Ok(stats) => {
                let report = json!({
                    "device": device.name,
                    "endpoint_id": device.endpoint_id,
                    "converged": true,
                    "stats": stats,
                });
                context.output.emit(&report, || {
                    format!("{}: {}", device.name, describe_stats(&stats))
                })?;
            }
            Err(error) => {
                failures += 1;
                eprintln!("error: {}: {error:#}", device.name);
            }
        }
    }
    if failures > 0 {
        bail!("sync failed with {failures} of {} device(s)", targets.len());
    }
    Ok(())
}

async fn sync_one(
    node: &DsotNode,
    store: &SharedStore,
    device: &PairedDevice,
    addrs: &[SocketAddr],
) -> Result<SyncStats> {
    let stats = node.sync_with(peer_addr(device, addrs)?).await?;
    store.with(|store| store.library().touch_device(&device.endpoint_id))?;
    Ok(stats)
}

/// How to reach a device, with any addresses known in advance.
pub fn peer_addr(device: &PairedDevice, addrs: &[SocketAddr]) -> Result<EndpointAddr> {
    let id: EndpointId = device
        .endpoint_id
        .parse()
        .context("the registry entry has an invalid endpoint id")?;
    let addr = EndpointAddr::new(id);
    Ok(addrs.iter().fold(addr, |addr, ip| addr.with_ip_addr(*ip)))
}
