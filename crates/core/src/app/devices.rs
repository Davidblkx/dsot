//! The devices sharing this library.

use serde::Serialize;
use uuid::Uuid;

use super::{App, TaskKind, optional, tasks};
use crate::error::{DsotError, Result};
use crate::model::PairedDevice;
use crate::network::{DsotNode, EndpointAddr, NetworkSyncReport, PairingTicket, SyncOutcome};

/// Title of a sync with the whole network.
pub(super) const ALL_DEVICES: &str = "Sync with all devices";

/// This device.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub name: String,
    pub endpoint_id: String,
    pub library_id: Uuid,
    /// Whether other devices can connect.
    pub online: bool,
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceList {
    pub this: DeviceInfo,
    pub paired: Vec<PairedDevice>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairReport {
    pub device: PairedDevice,
    /// The first sync. If it failed it can be repeated.
    pub sync: SyncOutcome,
}

impl App {
    pub async fn device_list(&self) -> Result<DeviceList> {
        Ok(DeviceList {
            this: self.device_info().await?,
            paired: self.devices().await?,
        })
    }

    fn own_endpoint(&self) -> String {
        self.0.identity.endpoint_id().to_string()
    }

    async fn online_node(&self) -> Result<std::sync::Arc<DsotNode>> {
        self.node()
            .await
            .ok_or_else(|| DsotError::Offline("this device is not connected to others".into()))
    }

    pub async fn device_info(&self) -> Result<DeviceInfo> {
        let library_id = self.0.store.with_async(|store| Ok(store.library_id()));
        let library_id = library_id.await?;
        let node = self.node().await;
        let addresses = node.as_ref().map(|node| {
            let addr = node.addr();
            addr.ip_addrs().map(ToString::to_string).collect()
        });
        Ok(DeviceInfo {
            name: self.config().device.name,
            endpoint_id: self.own_endpoint(),
            library_id,
            online: node.is_some(),
            addresses: addresses.unwrap_or_default(),
        })
    }

    /// Paired devices, without this one.
    pub async fn devices(&self) -> Result<Vec<PairedDevice>> {
        let own = self.own_endpoint();
        self.library(move |library| library.peers(&own)).await
    }

    /// A ticket for one device, replacing the previous one.
    pub async fn invite(&self) -> Result<String> {
        self.online_node().await?.invite().await?.encode()
    }

    /// Join the library of the device that made the ticket, and sync.
    ///
    /// Fails with [`DsotError::LibraryNotEmpty`] if this device already has a
    /// library, unless it may be replaced. The ticket can then be used again.
    pub async fn pair(&self, ticket: &str, replace: bool) -> Result<PairReport> {
        let ticket: PairingTicket = ticket.trim().parse()?;
        let node = self.online_node().await?;
        // An import would continue to fill the library that gets replaced.
        let _working = match replace {
            true => Some(self.0.working.lock().await),
            false => None,
        };
        // It would add the files of the replaced library as well.
        let _paused = match replace {
            true => Some(self.0.mirror.pause().await),
            false => None,
        };
        let _syncing = self.0.syncing.lock().await;
        let device = node.pair(&ticket, replace).await?;
        let report = self
            .sync_one(&node, device.clone(), Some(ticket.endpoint_addr()))
            .await?;
        let sync = report.outcomes.into_iter().next();
        let sync = sync.ok_or_else(tasks::not_started)?;
        Ok(PairReport { device, sync })
    }

    /// Revoke the access of a device, by name, endpoint id or entry id.
    pub async fn unpair(&self, target: String) -> Result<PairedDevice> {
        let own = self.own_endpoint();
        self.library(move |library| {
            let device = library.find_peer(&own, &target)?;
            library.remove_device(&device.endpoint_id)?;
            Ok(device)
        })
        .await
    }

    /// Sync with one device, or with the whole network.
    pub async fn sync(&self, target: Option<String>) -> Result<NetworkSyncReport> {
        let Some(target) = optional(target) else {
            return self.sync_network().await;
        };
        let node = self.online_node().await?;
        let own = self.own_endpoint();
        let find = self.library(move |library| library.find_peer(&own, &target));
        let device = find.await?;
        let _syncing = self.0.syncing.lock().await;
        self.sync_one(&node, device, None).await
    }

    async fn sync_one(
        &self,
        node: &DsotNode,
        device: PairedDevice,
        addr: Option<EndpointAddr>,
    ) -> Result<NetworkSyncReport> {
        let title = format!("Sync with {}", device.name);
        let task = self.0.tasks.start(TaskKind::Sync, title);
        let progress = task.progress().clone();
        progress.set_total(1);
        let outcome = node.sync_device_watched(device, addr, &progress).await;
        let result = outcome.map(|outcome| {
            let mut report = NetworkSyncReport::default();
            report.add(outcome);
            report.stopped = progress.is_cancelled();
            report
        });
        task.settle_sync(&result);
        self.0.mirror.wake();
        result
    }

    /// Catch up with the device seen last, then exchange news with the others.
    pub async fn sync_network(&self) -> Result<NetworkSyncReport> {
        let node = self.online_node().await?;
        let task = self.0.tasks.start(TaskKind::Sync, ALL_DEVICES);
        let progress = task.progress().clone();
        let _syncing = tokio::select! {
            guard = self.0.syncing.lock() => guard,
            () = progress.cancelled() => return Err(tasks::not_started()),
        };
        let result = node.sync_network_watched(None, &progress).await;
        task.settle_sync(&result);
        self.0.mirror.wake();
        result
    }
}
