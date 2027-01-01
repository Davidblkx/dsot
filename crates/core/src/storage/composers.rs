//! Composers and the albums they wrote.

use std::collections::HashSet;

use serde::Serialize;

use super::entities::LibraryEntity;
use super::library::LibraryService;
use super::writes::Batch;
use crate::error::Result;
use crate::model::{Composer, EntityId, ReleaseGroup, ReleaseGroupComposer};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComposerSummary {
    #[serde(flatten)]
    pub composer: Composer,
    pub album_count: usize,
}

impl LibraryService<'_> {
    pub fn list_composer_summaries(&self) -> Result<Vec<ComposerSummary>> {
        let sql = format!(
            "SELECT c.*, COALESCE(n.albums, 0) AS album_count FROM composers c
             LEFT JOIN (
                 SELECT l.composer_id AS by, count(DISTINCT g.id) AS albums
                 FROM release_group_composers l
                 JOIN release_groups g ON g.id = l.release_group_id AND g.deleted = 0
                 WHERE l.deleted = 0 GROUP BY l.composer_id
             ) n ON n.by = c.id
             WHERE c.deleted = 0 ORDER BY {}",
            Composer::ORDER_BY
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map([], |row| {
            Ok(ComposerSummary {
                composer: Composer::from_row(row)?,
                album_count: row.get("album_count")?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn composers_of(&self, release_group_id: EntityId) -> Result<Vec<Composer>> {
        self.select(
            "deleted = 0 AND id IN (SELECT composer_id FROM release_group_composers
                                    WHERE release_group_id = ?1 AND deleted = 0)",
            &[&release_group_id],
        )
    }

    /// Delete a composer. The albums stay.
    pub fn delete_composer(&mut self, id: EntityId) -> Result<()> {
        self.require::<Composer>(id)?;
        let mut batch = Batch::default();
        let links = self.select("composer_id = ?1 AND deleted = 0", &[&id])?;
        for link in links {
            let link: ReleaseGroupComposer = link;
            batch.delete::<ReleaseGroupComposer>(link.id);
        }
        batch.delete::<Composer>(id);
        self.save(batch)
    }

    /// Make these the composers of an album, instead of those it has.
    pub fn set_album_composers(
        &mut self,
        album: EntityId,
        composers: &[EntityId],
    ) -> Result<Vec<Composer>> {
        self.require::<ReleaseGroup>(album)?;
        let mut missing = HashSet::new();
        for id in composers {
            self.require::<Composer>(*id)?;
            missing.insert(*id);
        }
        let mut batch = Batch::default();
        let links = self.select("release_group_id = ?1 AND deleted = 0", &[&album])?;
        for link in links {
            let link: ReleaseGroupComposer = link;
            // Also gets rid of links that devices made twice.
            if !missing.remove(&link.composer_id) {
                batch.delete::<ReleaseGroupComposer>(link.id);
            }
        }
        for id in missing {
            batch.put(self, &ReleaseGroupComposer::new(album, id))?;
        }
        self.save(batch)?;
        self.composers_of(album)
    }
}
