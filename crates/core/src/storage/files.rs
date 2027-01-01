//! Synced file metadata: assets and the places they can be fetched from.

use std::cmp::Reverse;

use rusqlite::ToSql;

use super::{LibraryEntity, LibraryService};
use crate::error::Result;
use crate::model::{
    Artist, AudioAsset, BackendKind, EntityId, FileLocation, Recording, Release, ReleaseGroup,
    Track,
};

/// A track with the release it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placement {
    pub track: Track,
    pub release: Release,
    pub group: ReleaseGroup,
}

impl LibraryService<'_> {
    /// If several devices indexed the same file, the oldest entry wins.
    pub fn find_asset_by_blake3(&self, blake3: &str) -> Result<Option<AudioAsset>> {
        Ok(self.assets_by_blake3(blake3)?.into_iter().next())
    }

    /// Every entry for the same content; devices that index a file before
    /// syncing with each other create one each.
    pub fn assets_by_blake3(&self, blake3: &str) -> Result<Vec<AudioAsset>> {
        self.select("blake3 = ?1 AND deleted = 0", &[&blake3])
    }

    /// Title of the recording of an asset, if it is known.
    pub fn title_of(&self, asset: &AudioAsset) -> Result<Option<String>> {
        let Some(id) = asset.recording_id else {
            return Ok(None);
        };
        let recording = self.get::<Recording>(id)?;
        Ok(recording.map(|recording| recording.title))
    }

    pub fn assets_of(&self, recording_id: EntityId) -> Result<Vec<AudioAsset>> {
        self.select("recording_id = ?1 AND deleted = 0", &[&recording_id])
    }

    /// The files of a recording, best first: those on this device, then lossless
    /// ones, then those with more data per second.
    pub fn playable_assets_of(&self, recording_id: EntityId) -> Result<Vec<AudioAsset>> {
        let mut assets = Vec::new();
        for asset in self.assets_of(recording_id)? {
            let is_here = !self.local_files_by_blake3(&asset.blake3)?.is_empty();
            assets.push((is_here, asset));
        }
        assets.sort_by_key(|(is_here, asset)| {
            let quality = (*is_here, asset.codec.is_lossless(), asset.bitrate_kbps);
            (Reverse(quality), asset.id)
        });
        Ok(assets.into_iter().map(|(_, asset)| asset).collect())
    }

    pub fn playable_asset_of(&self, recording_id: EntityId) -> Result<Option<EntityId>> {
        let assets = self.playable_assets_of(recording_id)?;
        Ok(assets.first().map(|asset| asset.id))
    }

    /// Assets of the recordings on a release.
    pub fn assets_of_release(&self, release_id: EntityId) -> Result<Vec<AudioAsset>> {
        self.require::<Release>(release_id)?;
        self.select(
            "deleted = 0 AND recording_id IN (
                 SELECT recording_id FROM tracks WHERE release_id = ?1 AND deleted = 0)",
            &[&release_id],
        )
    }

    /// Assets of the recordings by an artist, on a release or not.
    pub fn assets_of_artist(&self, artist_id: EntityId) -> Result<Vec<AudioAsset>> {
        self.require::<Artist>(artist_id)?;
        self.select(
            "deleted = 0 AND recording_id IN (
                 SELECT t.recording_id FROM tracks t
                 JOIN releases r ON r.id = t.release_id AND r.deleted = 0
                 JOIN release_groups g ON g.id = r.release_group_id AND g.deleted = 0
                 WHERE g.artist_id = ?1 AND t.deleted = 0
                 UNION
                 SELECT id FROM recordings WHERE artist_id = ?1 AND deleted = 0)",
            &[&artist_id],
        )
    }

    /// Where a recording was released, oldest entry first.
    pub fn tracks_with(&self, recording_id: EntityId) -> Result<Vec<Track>> {
        let mut tracks: Vec<Track> =
            self.select("recording_id = ?1 AND deleted = 0", &[&recording_id])?;
        tracks.sort_by_key(|track| track.id);
        Ok(tracks)
    }

    /// Every complete place of a recording in the catalog, oldest entry first.
    /// Virtual editions come last, as the files belong to the other releases.
    pub(crate) fn placements_of(&self, recording_id: EntityId) -> Result<Vec<Placement>> {
        let mut placements = Vec::new();
        for track in self.tracks_with(recording_id)? {
            let Some(release) = self.get::<Release>(track.release_id)? else {
                continue;
            };
            if let Some(group) = self.get(release.release_group_id)? {
                placements.push(Placement {
                    track,
                    release,
                    group,
                });
            }
        }
        placements.sort_by_key(|placement| placement.release.is_virtual());
        Ok(placements)
    }

    pub fn locations_of(&self, asset_id: EntityId) -> Result<Vec<FileLocation>> {
        self.select("asset_id = ?1 AND deleted = 0", &[&asset_id])
    }

    /// Locations recorded for any entry of the same content, without those that
    /// hold an older version of it.
    pub fn locations_by_blake3(&self, blake3: &str) -> Result<Vec<FileLocation>> {
        let mut locations: Vec<FileLocation> = self.select(
            "deleted = 0 AND asset_id IN (
                 SELECT id FROM audio_assets WHERE blake3 = ?1 AND deleted = 0)",
            &[&blake3],
        )?;
        locations.retain(|location| location.holds(blake3));
        Ok(locations)
    }

    /// Whether the library ever had this content, even if it was deleted.
    pub(crate) fn has_seen_content(&self, blake3: &str) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM audio_assets WHERE blake3 = ?1)";
        let mut statement = self.store.conn.prepare_cached(sql)?;
        Ok(statement.query_row([blake3], |row| row.get(0))?)
    }

    pub fn locations_in(&self, kind: &BackendKind, backend_ref: &str) -> Result<Vec<FileLocation>> {
        self.select(
            "backend_kind = ?1 AND backend_ref = ?2 AND deleted = 0",
            &[&kind.as_str(), &backend_ref],
        )
    }

    /// Record that a backend holds an asset. Does nothing if already known.
    pub fn register_location(
        &mut self,
        asset_id: EntityId,
        kind: BackendKind,
        backend_ref: &str,
        locator: &str,
    ) -> Result<FileLocation> {
        let known: Vec<FileLocation> = self.select(
            "asset_id = ?1 AND backend_kind = ?2 AND backend_ref = ?3 AND locator = ?4
             AND deleted = 0",
            &[&asset_id, &kind.as_str(), &backend_ref, &locator],
        )?;
        if let Some(location) = known.into_iter().next() {
            return Ok(location);
        }
        let location = FileLocation::new(asset_id, kind, backend_ref, locator);
        self.put(&location)?;
        Ok(location)
    }

    /// Record that a backend no longer holds an asset.
    pub fn remove_location(
        &mut self,
        asset_id: EntityId,
        kind: &BackendKind,
        backend_ref: &str,
    ) -> Result<()> {
        let params: &[&dyn ToSql] = &[&asset_id, &kind.as_str(), &backend_ref];
        let locations: Vec<FileLocation> = self.select(
            "asset_id = ?1 AND backend_kind = ?2 AND backend_ref = ?3 AND deleted = 0",
            params,
        )?;
        for location in locations {
            self.delete::<FileLocation>(location.id())?;
        }
        Ok(())
    }

    /// The oldest recording with this ISRC, written with or without hyphens.
    pub fn find_by_isrc(&self, isrc: &str) -> Result<Option<Recording>> {
        let isrc = isrc.replace('-', "");
        let mut found: Vec<Recording> = self.select(
            "replace(isrc, '-', '') = ?1 COLLATE NOCASE AND deleted = 0",
            &[&isrc],
        )?;
        found.sort_by_key(|recording| recording.id);
        Ok(found.into_iter().next())
    }
}
