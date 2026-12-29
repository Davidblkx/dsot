//! Files and pins of this device. Nothing here touches `sync_cells`.

use rusqlite::{OptionalExtension, Row, ToSql};
use uuid::Uuid;

use super::LibraryService;
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, EntityId, FilePin, LocalFile, LocalFileSource};

impl LibraryService<'_> {
    pub fn upsert_local_file(&mut self, file: &LocalFile) -> Result<()> {
        self.execute(
            "INSERT INTO local_files (volume_name, rel_path, blake3, source, mtime_ms, byte_size,
                                      last_accessed_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (volume_name, rel_path) DO UPDATE SET
                 blake3 = excluded.blake3, source = excluded.source,
                 mtime_ms = excluded.mtime_ms, byte_size = excluded.byte_size,
                 last_accessed_ms = excluded.last_accessed_ms",
            &[
                &file.volume_name,
                &file.rel_path,
                &file.blake3,
                &file.source.as_str(),
                &file.mtime_ms,
                &file.byte_size,
                &file.last_accessed_ms,
            ],
        )
    }

    pub fn local_file(&self, volume_name: &str, rel_path: &str) -> Result<Option<LocalFile>> {
        let filter = "volume_name = ?1 AND rel_path = ?2";
        Ok(self.local(filter, &[&volume_name, &rel_path])?.pop())
    }

    pub fn local_files_by_blake3(&self, blake3: &str) -> Result<Vec<LocalFile>> {
        self.local("blake3 = ?1", &[&blake3])
    }

    pub fn local_files_in_volume(&self, volume_name: &str) -> Result<Vec<LocalFile>> {
        self.local("volume_name = ?1", &[&volume_name])
    }

    /// Files directly in a folder, given without a trailing slash.
    pub(crate) fn local_files_in_folder(
        &self,
        volume_name: &str,
        folder: &str,
    ) -> Result<Vec<LocalFile>> {
        let prefix = if folder.is_empty() {
            String::new()
        } else {
            format!("{folder}/")
        };
        // '0' is the character after '/', so this only visits the folder.
        let end = format!("{folder}0");
        let mut files = if folder.is_empty() {
            self.local_files_in_volume(volume_name)?
        } else {
            let filter = "volume_name = ?1 AND rel_path > ?2 AND rel_path < ?3";
            self.local(filter, &[&volume_name, &prefix, &end])?
        };
        files.retain(|file| {
            let name = file.rel_path.strip_prefix(&prefix);
            name.is_some_and(|name| !name.contains('/'))
        });
        Ok(files)
    }

    /// Record that a file got another path in the same volume.
    pub(crate) fn rename_local_file(
        &mut self,
        volume_name: &str,
        from: &str,
        to: &str,
    ) -> Result<()> {
        self.execute(
            "UPDATE local_files SET rel_path = ?3 WHERE volume_name = ?1 AND rel_path = ?2",
            &[&volume_name, &from, &to],
        )
    }

    /// Least recently used files first.
    pub fn local_files_by_source(&self, source: LocalFileSource) -> Result<Vec<LocalFile>> {
        self.local("source = ?1", &[&source.as_str()])
    }

    pub fn volume_has_files(&self, volume_name: &str) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM local_files WHERE volume_name = ?1)";
        let mut statement = self.store.conn.prepare_cached(sql)?;
        Ok(statement.query_row([volume_name], |row| row.get(0))?)
    }

    pub fn remove_local_file(&mut self, volume_name: &str, rel_path: &str) -> Result<()> {
        self.execute(
            "DELETE FROM local_files WHERE volume_name = ?1 AND rel_path = ?2",
            &[&volume_name, &rel_path],
        )
    }

    /// Record that a file was used.
    pub fn touch_local_file(
        &mut self,
        volume_name: &str,
        rel_path: &str,
        now_ms: i64,
    ) -> Result<()> {
        self.execute(
            "UPDATE local_files SET last_accessed_ms = ?3
             WHERE volume_name = ?1 AND rel_path = ?2",
            &[&volume_name, &rel_path, &now_ms],
        )
    }

    /// Keep an asset on this device. Pinning again keeps the original date.
    pub fn pin_asset(&mut self, asset_id: EntityId) -> Result<()> {
        self.require::<AudioAsset>(asset_id)?;
        let now = self.now_ms();
        self.execute(
            "INSERT INTO file_pins (asset_id, pinned_at_ms) VALUES (?1, ?2)
             ON CONFLICT (asset_id) DO NOTHING",
            &[&asset_id, &now],
        )
    }

    pub fn unpin_asset(&mut self, asset_id: EntityId) -> Result<()> {
        self.execute("DELETE FROM file_pins WHERE asset_id = ?1", &[&asset_id])
    }

    pub fn is_pinned(&self, asset_id: EntityId) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM file_pins WHERE asset_id = ?1)";
        let mut statement = self.store.conn.prepare_cached(sql)?;
        Ok(statement.query_row([asset_id], |row| row.get(0))?)
    }

    pub fn list_pins(&self) -> Result<Vec<FilePin>> {
        let sql = "SELECT asset_id, pinned_at_ms FROM file_pins ORDER BY pinned_at_ms, asset_id";
        let mut statement = self.store.conn.prepare_cached(sql)?;
        let rows = statement.query_map([], |row| {
            Ok(FilePin {
                asset_id: row.get(0)?,
                pinned_at_ms: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether any entry for this content is pinned.
    pub fn is_content_pinned(&self, blake3: &str) -> Result<bool> {
        let sql = "SELECT EXISTS (
                       SELECT 1 FROM file_pins p JOIN audio_assets a ON a.id = p.asset_id
                       WHERE a.blake3 = ?1 AND a.deleted = 0)";
        let mut statement = self.store.conn.prepare_cached(sql)?;
        Ok(statement.query_row([blake3], |row| row.get(0))?)
    }

    /// Identifier expected in the marker file of a volume.
    pub fn volume_id(&self, volume_name: &str) -> Result<Option<Uuid>> {
        let sql = "SELECT volume_id FROM local_volumes WHERE volume_name = ?1";
        let mut statement = self.store.conn.prepare_cached(sql)?;
        let text: Option<String> = statement
            .query_row([volume_name], |row| row.get(0))
            .optional()?;
        text.map(|text| {
            Uuid::parse_str(&text)
                .map_err(|_| DsotError::CorruptMetadata(format!("volume id {text}")))
        })
        .transpose()
    }

    pub(crate) fn set_volume_id(&mut self, volume_name: &str, id: Uuid) -> Result<()> {
        self.execute(
            "INSERT INTO local_volumes (volume_name, volume_id) VALUES (?1, ?2)
             ON CONFLICT (volume_name) DO UPDATE SET volume_id = excluded.volume_id",
            &[&volume_name, &id.to_string()],
        )
    }

    pub(crate) fn now_ms(&self) -> i64 {
        i64::try_from(self.store.clock.now_ms()).unwrap_or(i64::MAX)
    }

    fn execute(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<()> {
        self.store.conn.prepare_cached(sql)?.execute(params)?;
        Ok(())
    }

    fn local(&self, filter: &str, params: &[&dyn ToSql]) -> Result<Vec<LocalFile>> {
        let sql = format!(
            "SELECT * FROM local_files WHERE {filter}
             ORDER BY last_accessed_ms, volume_name, rel_path"
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map(params, local_file_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn local_file_from_row(row: &Row<'_>) -> rusqlite::Result<LocalFile> {
    let source: String = row.get("source")?;
    Ok(LocalFile {
        volume_name: row.get("volume_name")?,
        rel_path: row.get("rel_path")?,
        blake3: row.get("blake3")?,
        source: if source == LocalFileSource::Cache.as_str() {
            LocalFileSource::Cache
        } else {
            LocalFileSource::Volume // never evicted, so the safe reading
        },
        mtime_ms: row.get("mtime_ms")?,
        byte_size: row.get("byte_size")?,
        last_accessed_ms: row.get("last_accessed_ms")?,
    })
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
