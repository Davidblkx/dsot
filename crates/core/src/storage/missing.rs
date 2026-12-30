//! Content that a storage does not have yet.

use rusqlite::{ToSql, named_params};

use super::LibraryService;
use crate::error::Result;
use crate::model::EntityId;

/// Which copies count when looking for missing content.
#[derive(Debug, Clone, Default)]
pub(crate) struct MissingQuery {
    /// The storage to fill: a local volume, or else an S3 backend.
    pub target: String,
    pub is_local: bool,
    /// Volumes, devices and S3 backends it can be filled from. Those that are
    /// not configured any more must not be in here.
    pub volumes: Vec<String>,
    pub peers: Vec<String>,
    pub s3: Vec<String>,
}

/// Content of the target storage, by hash.
const IN_VOLUME: &str = "SELECT blake3 FROM local_files WHERE volume_name = :target";
/// Object keys end with the hash. Those of older versions of a file do not
/// match it any more.
const IN_BUCKET: &str = "SELECT b.blake3 FROM file_locations l
    JOIN audio_assets b ON b.id = l.asset_id AND b.deleted = 0
    WHERE l.backend_kind = 's3' AND l.backend_ref = :target AND l.deleted = 0
      AND substr(l.locator, -64) = b.blake3";

impl LibraryService<'_> {
    /// Assets with content that the target lacks and something else has, the
    /// latest first. Several entries for the same content count once.
    pub(crate) fn missing_assets(&self, query: &MissingQuery) -> Result<Vec<(EntityId, String)>> {
        let present = if query.is_local { IN_VOLUME } else { IN_BUCKET };
        let sql = format!(
            "SELECT max(a.id), a.blake3 FROM audio_assets a
             WHERE a.deleted = 0 AND a.blake3 NOT IN ({present})
               AND (EXISTS (
                     SELECT 1 FROM local_files f WHERE f.blake3 = a.blake3
                       AND f.volume_name IN (SELECT value FROM json_each(:volumes)))
                 OR EXISTS (
                     SELECT 1 FROM file_locations l
                     WHERE l.asset_id = a.id AND l.deleted = 0
                       AND substr(l.locator, -64) = a.blake3
                       AND ((l.backend_kind = 'peer'
                             AND l.backend_ref IN (SELECT value FROM json_each(:peers)))
                         OR (l.backend_kind = 's3'
                             AND l.backend_ref IN (SELECT value FROM json_each(:s3))))))
             GROUP BY a.blake3 ORDER BY max(a.id) DESC"
        );
        let list = |names: &[String]| serde_json::Value::from(names).to_string();
        let (volumes, peers, s3) = (list(&query.volumes), list(&query.peers), list(&query.s3));
        let params: &[(&str, &dyn ToSql)] = named_params! {
            ":target": query.target, ":volumes": volumes, ":peers": peers, ":s3": s3,
        };
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map(params, |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
