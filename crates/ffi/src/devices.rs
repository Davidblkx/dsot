use dsot_core::{app, model};

use crate::app::DsotApp;
use crate::error::Result;
use crate::records::convert;

/// This device.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DeviceInfo {
    pub name: String,
    pub endpoint_id: String,
    /// Whether other devices can connect.
    pub online: bool,
    pub addresses: Vec<String>,
}

impl From<app::DeviceInfo> for DeviceInfo {
    fn from(info: app::DeviceInfo) -> Self {
        Self {
            name: info.name,
            endpoint_id: info.endpoint_id,
            online: info.online,
            addresses: info.addresses,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PairedDevice {
    pub endpoint_id: String,
    pub name: String,
    pub last_seen_ms: Option<i64>,
}

impl From<model::PairedDevice> for PairedDevice {
    fn from(device: model::PairedDevice) -> Self {
        Self {
            endpoint_id: device.endpoint_id,
            name: device.name,
            last_seen_ms: device.last_seen_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SyncStats {
    pub cells_sent: u64,
    pub cells_received: u64,
}

/// Either `stats` or `error` is set.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SyncOutcome {
    pub device: PairedDevice,
    pub stats: Option<SyncStats>,
    pub error: Option<String>,
}

impl From<app::SyncOutcome> for SyncOutcome {
    fn from(outcome: app::SyncOutcome) -> Self {
        Self {
            device: outcome.device.into(),
            stats: outcome.stats.map(|stats| SyncStats {
                cells_sent: stats.cells_sent,
                cells_received: stats.cells_received,
            }),
            error: outcome.error,
        }
    }
}

#[uniffi::export]
impl DsotApp {
    pub fn device_info(&self) -> Result<DeviceInfo> {
        self.run(self.app.device_info()).map(Into::into)
    }

    pub fn list_devices(&self) -> Result<Vec<PairedDevice>> {
        self.run(self.app.devices()).map(convert)
    }

    /// Text to enter on another device. It works once.
    pub fn create_pairing_ticket(&self) -> Result<String> {
        self.run(self.app.invite())
    }

    /// Pair with the device that made the ticket and sync for the first time.
    pub fn pair_device(&self, ticket: String) -> Result<SyncOutcome> {
        let report = self.run(self.app.pair(ticket.trim()))?;
        Ok(report.sync.into())
    }

    pub fn unpair_device(&self, endpoint_id: String) -> Result<()> {
        self.run(self.app.unpair(endpoint_id)).map(drop)
    }

    /// Sync with a device by its name or id, or with all of them.
    #[uniffi::method(default(target = None))]
    pub fn sync_now(&self, target: Option<String>) -> Result<Vec<SyncOutcome>> {
        self.run(self.app.sync(target)).map(convert)
    }
}
