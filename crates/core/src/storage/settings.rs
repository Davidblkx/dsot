//! Settings that all devices share.

use std::path::Path;
use std::sync::Arc;

use rusqlite::{Connection, OpenFlags};
use tokio::sync::watch;

use super::entities::LibraryEntity;
use super::library::LibraryService;
use super::writes::Batch;
use super::{DsotStore, cells};
use crate::error::{DsotError, Result};
use crate::model::{LibrarySetting, SyncedSettings};
use crate::permissions::make_private;
use crate::sync::{CellValue, DELETED_COLUMN};

/// Read the shared settings without opening the library, which another process
/// may be using. There are none if there is no library yet.
pub fn read_synced_settings(data_dir: &Path) -> Result<SyncedSettings> {
    let path = data_dir.join("dsot.db");
    if !path.exists() {
        return Ok(SyncedSettings::default());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    // The library may still be the one of an older version.
    if !conn.table_exists(None, LibrarySetting::TABLE)? {
        return Ok(SyncedSettings::default());
    }
    read(&conn)
}

/// What cannot be understood is left out.
pub(super) fn read(conn: &Connection) -> Result<SyncedSettings> {
    let mut statement = conn.prepare_cached("SELECT * FROM library_settings WHERE deleted = 0")?;
    let rows = statement.query_map([], LibrarySetting::from_row)?;
    let mut settings = SyncedSettings::default();
    for row in rows {
        let setting = row?;
        let key = setting.setting_key;
        if setting.id != LibrarySetting::id_for(&key) {
            continue;
        }
        let value = setting.value_json.map(|json| serde_json::from_str(&json));
        match value.transpose() {
            Ok(value) => {
                settings.0.insert(key, value);
            }
            Err(_) => log::warn!("the shared value of `{key}` is not valid JSON"),
        }
    }
    Ok(settings)
}

/// Keep other users of this computer from reading the library, as some settings
/// are credentials.
pub(super) fn protect(data_dir: &Path) -> Result<()> {
    let path = data_dir.join("dsot.db");
    make_private(&path).map_err(DsotError::io(&path))?;
    for name in ["dsot.db-wal", "dsot.db-shm"] {
        let path = data_dir.join(name);
        if path.exists() {
            make_private(&path).map_err(DsotError::io(&path))?;
        }
    }
    Ok(())
}

impl DsotStore {
    /// The settings that all devices share, now and whenever they change.
    pub fn synced_settings(&self) -> watch::Receiver<Arc<SyncedSettings>> {
        self.settings.subscribe()
    }

    pub(super) fn publish_settings(&self) -> Result<()> {
        let settings = read(&self.conn)?;
        self.settings.send_replace(Arc::new(settings));
        Ok(())
    }
}

impl LibraryService<'_> {
    /// Share these settings with all devices, all at once.
    pub fn put_settings(&mut self, settings: &SyncedSettings) -> Result<()> {
        let mut batch = Batch::default();
        for (key, value) in &settings.0 {
            self.put_setting(&mut batch, &LibrarySetting::new(key, value.as_ref()))?;
        }
        self.save(batch)
    }

    /// Stop sharing a setting, so that every device uses its own `config.toml`
    /// again. Returns whether it was shared.
    pub fn remove_setting(&mut self, key: &str) -> Result<bool> {
        let id = LibrarySetting::id_for(key);
        let is_shared = self.get::<LibrarySetting>(id)?.is_some();
        if is_shared {
            self.delete::<LibrarySetting>(id)?;
        }
        Ok(is_shared)
    }

    /// Always writes the whole row. Otherwise, something older from another
    /// device could win against a part of this change.
    fn put_setting(&self, batch: &mut Batch, setting: &LibrarySetting) -> Result<()> {
        let stored = cells::row_cells(&self.store.conn, LibrarySetting::TABLE, setting.id)?;
        let names = LibrarySetting::COLUMNS.iter().map(|column| column.name);
        let mut changes: Vec<_> = names.zip(setting.to_values()).collect();
        changes.push((DELETED_COLUMN, CellValue::Int(0)));
        let is_new = |(name, value): &(&str, CellValue)| stored.get(*name) != Some(value);
        if changes.iter().any(is_new) {
            batch.put_row::<LibrarySetting>(setting.id, changes);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
