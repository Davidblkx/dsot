//! Versioned schema migrations, tracked in the `meta` table.

use rusqlite::{Connection, OptionalExtension};

use crate::error::{DsotError, Result};

/// Ordered migrations; the version is the 1-based position.
const MIGRATIONS: &[&str] = &[
    include_str!("sql/001_sync.sql"),
    include_str!("sql/002_library.sql"),
    include_str!("sql/003_files.sql"),
    include_str!("sql/004_recording_artist.sql"),
    include_str!("sql/005_external_ids.sql"),
    include_str!("sql/006_album_model.sql"),
    include_str!("sql/007_queues_and_playlists.sql"),
    include_str!("sql/008_library_settings.sql"),
];

const VERSION_KEY: &str = "schema_migration_version";

/// Apply pending migrations and return whether anything changed. Must run
/// inside a transaction.
pub(super) fn migrate(tx: &Connection) -> Result<bool> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;",
    )?;
    let current: usize = meta_parsed(tx, VERSION_KEY)?.unwrap_or(0);
    if current > MIGRATIONS.len() {
        return Err(DsotError::UnsupportedSchemaVersion {
            found: u32::try_from(current).unwrap_or(u32::MAX),
            supported: u32::try_from(MIGRATIONS.len()).unwrap_or(u32::MAX),
        });
    }
    let pending = &MIGRATIONS[current..];
    for sql in pending {
        tx.execute_batch(sql)?;
    }
    set_meta(tx, VERSION_KEY, &MIGRATIONS.len().to_string())?;
    Ok(!pending.is_empty())
}

pub(super) fn meta(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .prepare_cached("SELECT value FROM meta WHERE key = ?1")?
        .query_row([key], |row| row.get(0))
        .optional()?)
}

pub(super) fn meta_parsed<T: std::str::FromStr>(conn: &Connection, key: &str) -> Result<Option<T>> {
    meta(conn, key)?
        .map(|text| {
            text.parse()
                .map_err(|_| DsotError::CorruptMetadata(format!("{key} = {text}")))
        })
        .transpose()
}

pub(super) fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
    )?
    .execute([key, value])?;
    Ok(())
}

pub(super) fn remove_meta(conn: &Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM meta WHERE key = ?1", [key])?;
    Ok(())
}
