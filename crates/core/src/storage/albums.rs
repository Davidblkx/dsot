//! Albums as lists: of the whole library, of an artist or of a composer.

use std::collections::HashMap;

use rusqlite::ToSql;
use serde::Serialize;

use super::entities::LibraryEntity;
use super::library::LibraryService;
use super::writes::Batch;
use crate::error::{DsotError, Result};
use crate::model::{
    Artist, Composer, EntityId, Release, ReleaseGroup, ReleaseGroupContributor, ReleaseGroupType,
};

/// An album with what is needed to list and open it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AlbumSummary {
    #[serde(flatten)]
    pub release_group: ReleaseGroup,
    /// Empty if the artist was deleted.
    pub artist_name: String,
    pub release_count: usize,
    /// The release to open: the default one, or else the only one.
    pub effective_release_id: Option<EntityId>,
    /// The original year, or else that of the earliest release.
    pub effective_year: Option<i32>,
    pub composers: Vec<Composer>,
}

/// The albums of an artist by kind, each of them by year and title.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ArtistDiscography {
    /// Studio albums, and those of a type nobody knows.
    pub albums: Vec<AlbumSummary>,
    pub live_albums: Vec<AlbumSummary>,
    pub eps_and_singles: Vec<AlbumSummary>,
    /// Everything else is in here too.
    pub compilations_and_soundtracks: Vec<AlbumSummary>,
    /// Albums of others that the artist contributes to or has a recording on.
    pub appears_on: Vec<AlbumSummary>,
}

/// The release that opens an album. `default_edition` is only set if the
/// default release still exists.
const EDITIONS: &str = "
    LEFT JOIN artists a ON a.id = g.artist_id AND a.deleted = 0
    LEFT JOIN releases d
        ON d.id = g.default_release_id AND d.release_group_id = g.id AND d.deleted = 0
    LEFT JOIN (
        SELECT release_group_id, count(*) AS count, min(id) AS only_id,
               min(CASE WHEN release_date GLOB '[1-9][0-9][0-9][0-9]*'
                        THEN CAST(substr(release_date, 1, 4) AS INTEGER) END) AS year
        FROM releases WHERE deleted = 0 GROUP BY release_group_id
    ) e ON e.release_group_id = g.id";

const APPEARS_ON: &str = "g.artist_id <> ?1 AND g.id IN (
    SELECT release_group_id FROM release_group_contributors
    WHERE artist_id = ?1 AND deleted = 0
    UNION
    SELECT r.release_group_id FROM recordings c
    JOIN tracks t ON t.recording_id = c.id AND t.deleted = 0
    JOIN releases r ON r.id = t.release_id AND r.deleted = 0
    WHERE c.artist_id = ?1 AND c.deleted = 0)";

fn by_year(albums: &mut [AlbumSummary]) {
    albums.sort_by_cached_key(|album| {
        let group = &album.release_group;
        let year = album.effective_year;
        (year.is_none(), year, group.title.to_lowercase(), group.id)
    });
}

impl LibraryService<'_> {
    /// Every album, by title.
    pub fn list_albums(&self) -> Result<Vec<AlbumSummary>> {
        self.albums_where("1", &[])
    }

    pub fn album(&self, id: EntityId) -> Result<Option<AlbumSummary>> {
        Ok(self.albums_where("g.id = ?1", &[&id])?.pop())
    }

    /// By year.
    pub fn albums_by_composer(&self, composer: EntityId) -> Result<Vec<AlbumSummary>> {
        let filter = "g.id IN (SELECT release_group_id FROM release_group_composers
                               WHERE composer_id = ?1 AND deleted = 0)";
        let mut albums = self.albums_where(filter, &[&composer])?;
        by_year(&mut albums);
        Ok(albums)
    }

    pub fn artist_discography(&self, artist: EntityId) -> Result<ArtistDiscography> {
        let mut own = self.albums_where("g.artist_id = ?1", &[&artist])?;
        by_year(&mut own);
        let mut found = ArtistDiscography {
            appears_on: self.albums_where(APPEARS_ON, &[&artist])?,
            ..Default::default()
        };
        by_year(&mut found.appears_on);
        for album in own {
            let section = match album.release_group.primary_type {
                // Files often do not say, and most albums are studio albums.
                ReleaseGroupType::Album | ReleaseGroupType::Unknown => &mut found.albums,
                ReleaseGroupType::Live => &mut found.live_albums,
                ReleaseGroupType::Ep | ReleaseGroupType::Single => &mut found.eps_and_singles,
                _ => &mut found.compilations_and_soundtracks,
            };
            section.push(album);
        }
        Ok(found)
    }

    fn albums_where(&self, filter: &str, params: &[&dyn ToSql]) -> Result<Vec<AlbumSummary>> {
        let mut composers = self.composers_by_album(filter, params)?;
        let sql = format!(
            "SELECT g.*, COALESCE(a.name, '') AS artist_name, COALESCE(e.count, 0) AS editions,
                    COALESCE(d.id, CASE WHEN e.count = 1 THEN e.only_id END) AS opens,
                    COALESCE(g.first_release_year, e.year) AS year
             FROM release_groups g {EDITIONS}
             WHERE g.deleted = 0 AND {filter} ORDER BY g.title COLLATE NOCASE, g.id"
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map(params, |row| {
            let release_group = ReleaseGroup::from_row(row)?;
            Ok(AlbumSummary {
                artist_name: row.get("artist_name")?,
                release_count: row.get("editions")?,
                effective_release_id: row.get("opens")?,
                effective_year: row.get("year")?,
                composers: composers.remove(&release_group.id).unwrap_or_default(),
                release_group,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The composers of all albums that a filter finds, each of them once.
    fn composers_by_album(
        &self,
        filter: &str,
        params: &[&dyn ToSql],
    ) -> Result<HashMap<EntityId, Vec<Composer>>> {
        let sql = format!(
            "SELECT DISTINCT l.release_group_id AS album, c.* FROM release_group_composers l
             JOIN composers c ON c.id = l.composer_id AND c.deleted = 0
             WHERE l.deleted = 0 AND l.release_group_id IN (
                 SELECT g.id FROM release_groups g WHERE g.deleted = 0 AND {filter})
             ORDER BY COALESCE(c.sort_name, c.name) COLLATE NOCASE, c.id"
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map(params, |row| {
            Ok((row.get("album")?, Composer::from_row(row)?))
        })?;
        let mut found: HashMap<EntityId, Vec<Composer>> = HashMap::new();
        for row in rows {
            let (album, composer) = row?;
            found.entry(album).or_default().push(composer);
        }
        Ok(found)
    }

    /// The releases of an album, oldest first. Those without a date are last.
    pub fn editions_of(&self, release_group_id: EntityId) -> Result<Vec<Release>> {
        let mut releases = self.releases_of(release_group_id)?;
        releases.sort_by_cached_key(|release| {
            let date = release.release_date.clone();
            (date.is_none(), date, release.id)
        });
        Ok(releases)
    }

    /// Artists who take part in an album, apart from its main one.
    pub fn contributors_of(&self, release_group_id: EntityId) -> Result<Vec<Artist>> {
        self.select(
            "deleted = 0 AND id IN (SELECT artist_id FROM release_group_contributors
                                    WHERE release_group_id = ?1 AND deleted = 0)",
            &[&release_group_id],
        )
    }

    pub(super) fn contributions_of(
        &self,
        artist: EntityId,
    ) -> Result<Vec<ReleaseGroupContributor>> {
        self.select("artist_id = ?1 AND deleted = 0", &[&artist])
    }

    /// Does nothing if the artist is a contributor already.
    pub fn add_album_contributor(&mut self, album: EntityId, artist: EntityId) -> Result<()> {
        let group: ReleaseGroup = self.require(album)?;
        self.require::<Artist>(artist)?;
        if group.artist_id == artist {
            let message = "this is the artist of the album already";
            return Err(DsotError::InvalidInput(message.to_string()));
        }
        if self.contributions_to(album, artist)?.is_empty() {
            self.put(&ReleaseGroupContributor::new(album, artist))?;
        }
        Ok(())
    }

    pub fn remove_album_contributor(&mut self, album: EntityId, artist: EntityId) -> Result<()> {
        let links = self.contributions_to(album, artist)?;
        if links.is_empty() {
            return Err(DsotError::NotFound {
                entity: ReleaseGroupContributor::LABEL,
                id: artist.to_string(),
            });
        }
        let mut batch = Batch::default();
        for link in links {
            batch.delete::<ReleaseGroupContributor>(link.id);
        }
        self.save(batch)
    }

    /// Several if devices linked them at the same time.
    fn contributions_to(
        &self,
        album: EntityId,
        artist: EntityId,
    ) -> Result<Vec<ReleaseGroupContributor>> {
        self.select(
            "release_group_id = ?1 AND artist_id = ?2 AND deleted = 0",
            &[&album, &artist],
        )
    }
}

#[cfg(test)]
mod tests;
