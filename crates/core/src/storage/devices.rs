//! Registry of the devices sharing this library.

use super::LibraryService;
use crate::error::Result;
use crate::model::PairedDevice;

impl LibraryService<'_> {
    /// Registry entries for an endpoint. Devices pairing concurrently can
    /// create more than one.
    pub fn devices_by_endpoint(&self, endpoint_id: &str) -> Result<Vec<PairedDevice>> {
        self.select("endpoint_id = ?1 AND deleted = 0", &[&endpoint_id])
    }

    /// Add a device to the registry, or rename its existing entry.
    pub fn register_device(&mut self, endpoint_id: &str, name: &str) -> Result<PairedDevice> {
        let mut device = self
            .devices_by_endpoint(endpoint_id)?
            .into_iter()
            .next()
            .unwrap_or_else(|| PairedDevice::new(endpoint_id, name));
        device.name = name.to_string();
        self.put(&device)?;
        Ok(device)
    }

    /// Remove every registry entry of an endpoint, revoking its access.
    pub fn remove_device(&mut self, endpoint_id: &str) -> Result<()> {
        for device in self.devices_by_endpoint(endpoint_id)? {
            self.delete::<PairedDevice>(device.id)?;
        }
        Ok(())
    }

    /// Record a successful contact with a device locally (not synced, so
    /// repeated syncs remain zero-cell no-ops).
    pub fn touch_device(&mut self, endpoint_id: &str) -> Result<()> {
        let now = i64::try_from(self.store.clock.now_ms()).ok();
        self.store
            .conn
            .prepare_cached(
                "UPDATE paired_devices SET last_seen_ms = ?1
                 WHERE endpoint_id = ?2 AND deleted = 0",
            )?
            .execute((now, endpoint_id))?;
        Ok(())
    }

    /// Find devices by entity id, endpoint id or (case-insensitive) name.
    pub fn find_devices(&self, target: &str) -> Result<Vec<PairedDevice>> {
        let mut devices: Vec<PairedDevice> = self.list()?;
        devices.retain(|device| {
            device.id.to_string() == target
                || device.endpoint_id == target
                || device.name.to_lowercase() == target.to_lowercase()
        });
        Ok(devices)
    }
}
