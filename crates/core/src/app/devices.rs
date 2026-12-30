//! The devices sharing this library.

use serde::Serialize;
use uuid::Uuid;

use super::{App, optional};
use crate::error::{DsotError, Result};
use crate::model::PairedDevice;
use crate::network::{DsotNode, PairingTicket};
use crate::sync::SyncStats;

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

/// Result of syncing with one device: either `stats` or `error` is set.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceList {
    pub this: DeviceInfo,
    pub paired: Vec<PairedDevice>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncOutcome {
    pub device: PairedDevice,
    pub stats: Option<SyncStats>,
    pub error: Option<String>,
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
    pub async fn pair(&self, ticket: &str) -> Result<PairReport> {
        let ticket: PairingTicket = ticket.trim().parse()?;
        let node = self.online_node().await?;
        let device = node.pair(&ticket).await?;
        let sync = node.sync_with(ticket.endpoint_addr()).await;
        let sync = self.outcome(device.clone(), sync).await?;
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

    /// Sync with one device, or with all of them.
    pub async fn sync(&self, target: Option<String>) -> Result<Vec<SyncOutcome>> {
        let node = self.online_node().await?;
        let own = self.own_endpoint();
        let targets = self
            .library(move |library| match optional(target) {
                Some(target) => Ok(vec![library.find_peer(&own, &target)?]),
                None => library.peers(&own),
            })
            .await?;
        let mut outcomes = Vec::new();
        for device in targets {
            let sync = node.sync_with(device.endpoint_addr()?).await;
            outcomes.push(self.outcome(device, sync).await?);
        }
        Ok(outcomes)
    }

    async fn outcome(&self, device: PairedDevice, sync: Result<SyncStats>) -> Result<SyncOutcome> {
        let (stats, error) = match sync {
            Ok(stats) => {
                let endpoint = device.endpoint_id.clone();
                self.library(move |library| library.touch_device(&endpoint))
                    .await?;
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
}
