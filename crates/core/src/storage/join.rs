//! Moving this device from one library to another.

use data_encoding::HEXLOWER;
use rusqlite::Connection;
use serde::Serialize;
use uuid::Uuid;

use super::{DsotStore, LAST_HLC_KEY, LIBRARY_ID_KEY, migrations};
use crate::error::{DsotError, Result};
use crate::model::PairedDevice;
use crate::sync::{HlcClock, NodeId};

/// What is lost if the library on this device is replaced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LocalDataSummary {
    pub artists: u64,
    pub release_groups: u64,
    pub releases: u64,
    pub recordings: u64,
    pub inbox_items: u64,
    /// Without this device.
    pub paired_devices: u64,
}

impl DsotStore {
    /// Fail unless this device could switch to `library_id` without losing
    /// anything: either it already uses it, or it holds no data yet.
    pub fn check_can_join(&mut self, library_id: Uuid) -> Result<()> {
        if library_id == self.library_id || self.is_empty()? {
            return Ok(());
        }
        Err(DsotError::LibraryNotEmpty {
            local: self.library_id,
            remote: library_id,
            summary: self.local_data_summary()?,
        })
    }

    /// Switch to another library, see [`Self::check_can_join`].
    pub fn join_library(&mut self, library_id: Uuid) -> Result<()> {
        self.check_can_join(library_id)?;
        migrations::set_meta(&self.conn, LIBRARY_ID_KEY, &library_id.to_string())?;
        self.library_id = library_id;
        Ok(())
    }

    /// Forget the library and start over with an empty one. Does nothing if
    /// this device already uses it.
    ///
    /// No file is touched. The index of the files on this device is kept too:
    /// it says what is on the disks, whichever library that belongs to.
    pub fn replace_library(&mut self, library_id: Uuid) -> Result<()> {
        if library_id == self.library_id {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        tx.execute_batch("DELETE FROM sync_cells; DELETE FROM sync_merkle;")?;
        // Triggers keep the search indexes in line.
        for table in self.projectors.tables() {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        tx.execute("DELETE FROM file_pins", [])?; // they point to old assets
        migrations::remove_meta(&tx, super::queues::ACTIVE_QUEUE_KEY)?;
        migrations::remove_meta(&tx, LAST_HLC_KEY)?;
        migrations::set_meta(&tx, LIBRARY_ID_KEY, &library_id.to_string())?;
        tx.commit()?;
        self.library_id = library_id;
        self.clock = HlcClock::new(self.clock.node_id(), self.time.clone());
        self.publish_settings()
    }

    /// Settings do not count: nobody should have to replace a library because
    /// of them. They are merged when this device joins another one.
    pub fn is_empty(&self) -> Result<bool> {
        let sql = "SELECT NOT EXISTS (
            SELECT 1 FROM sync_cells WHERE table_name <> 'library_settings')";
        Ok(self.conn.query_row(sql, [], |row| row.get(0))?)
    }

    pub fn local_data_summary(&mut self) -> Result<LocalDataSummary> {
        let own = self.node_id();
        let devices: Vec<PairedDevice> = self.library().peers("")?;
        let others = devices.iter().filter(|device| !is_node(device, own));
        let paired_devices = others.count() as u64;
        let conn = &self.conn;
        Ok(LocalDataSummary {
            artists: count(conn, "artists")?,
            release_groups: count(conn, "release_groups")?,
            releases: count(conn, "releases")?,
            recordings: count(conn, "recordings")?,
            inbox_items: count(conn, "inbox_items")?,
            paired_devices,
        })
    }
}

fn count(conn: &Connection, table: &str) -> Result<u64> {
    let sql = format!("SELECT count(*) FROM {table} WHERE deleted = 0");
    Ok(conn.query_row(&sql, [], |row| row.get(0))?)
}

/// Other devices register this one, so it can be in its own list.
fn is_node(device: &PairedDevice, node: NodeId) -> bool {
    let key = HEXLOWER.decode(device.endpoint_id.as_bytes());
    key.is_ok_and(|key| NodeId::from_public_key_bytes(&key) == node)
}

#[cfg(test)]
#[path = "join_tests.rs"]
mod tests;
