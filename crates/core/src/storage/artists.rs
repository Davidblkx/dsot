//! Artists as a list, and finding and merging those that are the same.

mod duplicates;
mod enrich;
mod merge;

use serde::Serialize;

pub use duplicates::DuplicateArtistGroup;
pub use enrich::{EnrichArtistReport, EnrichArtistRequest, ExternalIdInput};
pub use merge::{MergeArtistsReport, MergeArtistsRequest};

use super::entities::LibraryEntity;
use super::library::LibraryService;
use crate::catalog::MUSICBRAINZ;
use crate::error::Result;
use crate::model::{Artist, Mbid};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArtistSummary {
    #[serde(flatten)]
    pub artist: Artist,
    pub release_count: usize,
}

/// Whether two names are written the same, apart from the case.
fn same(a: &str, b: &str) -> bool {
    folded(a) == folded(b)
}

fn folded(name: &str) -> String {
    name.trim().to_lowercase()
}

impl LibraryService<'_> {
    pub fn list_artist_summaries(&self) -> Result<Vec<ArtistSummary>> {
        let sql = format!(
            "SELECT a.*, COALESCE(c.releases, 0) AS release_count FROM artists a
             LEFT JOIN (
                 SELECT g.artist_id AS by, count(*) AS releases
                 FROM release_groups g JOIN releases r ON r.release_group_id = g.id
                 WHERE g.deleted = 0 AND r.deleted = 0 GROUP BY g.artist_id
             ) c ON c.by = a.id
             WHERE a.deleted = 0 ORDER BY {}",
            Artist::ORDER_BY
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map([], |row| {
            Ok(ArtistSummary {
                artist: Artist::from_row(row)?,
                release_count: row.get("release_count")?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Artists with this name, ignoring ASCII case. If there is none, the one
    /// artist that has it as an alias: such as after merging two artists, as
    /// files still name the other one.
    pub fn artists_named(&self, name: &str) -> Result<Vec<Artist>> {
        let named: Vec<Artist> =
            self.select("name = ?1 COLLATE NOCASE AND deleted = 0", &[&name])?;
        if !named.is_empty() {
            return Ok(named);
        }
        let known_as = self.select::<Artist>(
            "deleted = 0 AND id IN (SELECT artist_id FROM artist_aliases
                                    WHERE name = ?1 COLLATE NOCASE AND deleted = 0)",
            &[&name],
        )?;
        Ok(if known_as.len() == 1 {
            known_as
        } else {
            Vec::new()
        })
    }

    /// The artist with this MBID, or the one it was merged into.
    pub fn find_artist_by_mbid(&self, mbid: Mbid) -> Result<Option<Artist>> {
        match self.find_by_mbid(mbid)? {
            Some(artist) => Ok(Some(artist)),
            None => self.find_by_external_id(MUSICBRAINZ, &mbid.to_string()),
        }
    }

    /// Whether an artist has this name or alias.
    pub fn is_artist_called(&self, artist: &Artist, name: &str) -> Result<bool> {
        if same(&artist.name, name) {
            return Ok(true);
        }
        let aliases = self.aliases_of(artist.id)?;
        Ok(aliases.iter().any(|alias| same(&alias.name, name)))
    }
}

#[cfg(test)]
mod tests;
