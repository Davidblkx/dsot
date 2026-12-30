//! Syncing with all devices of the library as one network.

use n0_future::{BufferedStreamExt, StreamExt};
use serde::Serialize;

use super::{DsotNode, EndpointAddr};
use crate::error::Result;
use crate::model::PairedDevice;
use crate::sync::SyncStats;

/// Devices synced with at the same time, once this one is up to date.
const CONCURRENT_SYNCS: usize = 4;

/// Result of syncing with one device: either `stats` or `error` is set.
#[derive(Debug, Clone, Serialize)]
pub struct SyncOutcome {
    pub device: PairedDevice,
    pub stats: Option<SyncStats>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct NetworkSyncReport {
    pub peers_synced: usize,
    /// Devices that are offline or could not be synced with.
    pub peers_unreachable: usize,
    pub cells_sent: u64,
    pub cells_received: u64,
    pub outcomes: Vec<SyncOutcome>,
}

impl NetworkSyncReport {
    pub fn add(&mut self, outcome: SyncOutcome) {
        match outcome.stats {
            Some(stats) => {
                self.peers_synced += 1;
                self.cells_sent += stats.cells_sent;
                self.cells_received += stats.cells_received;
            }
            None => self.peers_unreachable += 1,
        }
        self.outcomes.push(outcome);
    }
}

impl DsotNode {
    /// Paired devices, the one last seen first.
    async fn freshest_peers(&self) -> Result<Vec<PairedDevice>> {
        let own = self.endpoint_id().to_string();
        let peers = self
            .store
            .with_async(move |store| store.library().peers(&own));
        let mut peers = peers.await?;
        peers.sort_by_key(|peer| std::cmp::Reverse(peer.last_seen_ms));
        Ok(peers)
    }

    /// Sync with a device at an address, or wherever it can be found. Only
    /// problems of this device are errors.
    pub async fn sync_device(
        &self,
        device: PairedDevice,
        addr: Option<EndpointAddr>,
    ) -> Result<SyncOutcome> {
        let synced = async {
            let addr = addr.map_or_else(|| device.endpoint_addr(), Ok)?;
            self.sync_with(addr).await
        };
        let (stats, error) = match synced.await {
            Ok(stats) => {
                self.mark_seen(&device.endpoint_id).await?;
                (Some(stats), None)
            }
            Err(error) => (None, Some(error.to_string())),
        };
        Ok(SyncOutcome {
            device,
            stats,
            error,
        })
    }

    /// Sync with every paired device but `except`: first catch up with the one
    /// seen last that can be reached, then exchange what the others lack.
    pub async fn sync_network(&self, except: Option<&str>) -> Result<NetworkSyncReport> {
        let mut peers = self.freshest_peers().await?;
        peers.retain(|peer| Some(peer.endpoint_id.as_str()) != except);
        let mut peers = peers.into_iter();
        let mut report = NetworkSyncReport::default();
        for peer in peers.by_ref() {
            report.add(self.sync_device(peer, None).await?);
            if report.peers_synced > 0 {
                break;
            }
        }
        let mut others = n0_future::stream::iter(peers)
            .map(|peer| self.sync_device(peer, None))
            .buffered_unordered(CONCURRENT_SYNCS);
        while let Some(outcome) = others.next().await {
            report.add(outcome?);
        }
        Ok(report)
    }

    /// Remember that a device was reached just now.
    pub(crate) async fn mark_seen(&self, endpoint_id: &str) -> Result<()> {
        let endpoint_id = endpoint_id.to_string();
        self.store
            .with_async(move |store| store.library().touch_device(&endpoint_id))
            .await
    }
}
