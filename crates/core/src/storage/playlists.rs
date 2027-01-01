//! Playlists: lists that only change when the user edits them.

use serde::Serialize;

use super::entities::LibraryEntity;
use super::library::LibraryService;
use super::lists::{PlaylistItemDetails, totals};
use super::writes::Batch;
use crate::error::Result;
use crate::model::{EntityId, Playlist, PlaylistItem};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaylistSummary {
    #[serde(flatten)]
    pub playlist: Playlist,
    pub track_count: usize,
    pub total_duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaylistDetails {
    #[serde(flatten)]
    pub playlist: Playlist,
    pub items: Vec<PlaylistItemDetails>,
}

impl LibraryService<'_> {
    /// Every playlist, by name.
    pub fn list_playlist_summaries(&self) -> Result<Vec<PlaylistSummary>> {
        let sql = format!(
            "SELECT p.*, COALESCE(n.tracks, 0) AS tracks, COALESCE(n.duration, 0) AS duration
             FROM playlists p LEFT JOIN ({}) n ON n.list = p.id
             WHERE p.deleted = 0 ORDER BY {}",
            totals::<PlaylistItem>(),
            Playlist::ORDER_BY
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let rows = statement.query_map([], |row| {
            Ok(PlaylistSummary {
                playlist: Playlist::from_row(row)?,
                track_count: row.get("tracks")?,
                total_duration_ms: row.get::<_, i64>("duration")?.unsigned_abs(),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn playlist_details(&self, id: EntityId) -> Result<PlaylistDetails> {
        Ok(PlaylistDetails {
            playlist: self.require(id)?,
            items: self.item_details::<PlaylistItem>(id)?,
        })
    }

    /// The recordings in a playlist, in order.
    pub fn recordings_in_playlist(&self, id: EntityId) -> Result<Vec<EntityId>> {
        self.require::<Playlist>(id)?;
        let items: Vec<PlaylistItem> = self.items_in(id)?;
        Ok(items.into_iter().map(|item| item.recording_id).collect())
    }

    /// Save a new playlist with these recordings.
    pub fn create_playlist(
        &mut self,
        playlist: &Playlist,
        recordings: &[EntityId],
    ) -> Result<PlaylistDetails> {
        let mut batch = Batch::default();
        batch.put(self, playlist)?;
        let items = self.new_items::<PlaylistItem>(playlist.id, recordings)?;
        self.arrange(&mut batch, items)?;
        self.save(batch)?;
        self.playlist_details(playlist.id)
    }

    /// Append recordings, also if they are in the playlist already.
    pub fn add_to_playlist(
        &mut self,
        id: EntityId,
        recordings: &[EntityId],
    ) -> Result<PlaylistDetails> {
        self.edit_playlist(id, |library, batch| {
            let items: Vec<PlaylistItem> = library.items_in(id)?;
            let new = library.new_items(id, recordings)?;
            library.insert_items(batch, &items, items.len(), new)
        })
    }

    pub fn remove_playlist_item(
        &mut self,
        id: EntityId,
        item: EntityId,
    ) -> Result<PlaylistDetails> {
        self.edit_playlist(id, |library, batch| {
            let items: Vec<PlaylistItem> = library.items_in(id)?;
            library.index_in(&items, id, item)?;
            batch.delete::<PlaylistItem>(item);
            Ok(())
        })
    }

    /// An index after the end is the last one.
    pub fn reorder_playlist_item(
        &mut self,
        id: EntityId,
        item: EntityId,
        new_index: usize,
    ) -> Result<PlaylistDetails> {
        self.edit_playlist(id, |library, batch| {
            library.move_item::<PlaylistItem>(batch, id, item, new_index)
        })
    }

    fn edit_playlist(
        &mut self,
        id: EntityId,
        edit: impl FnOnce(&Self, &mut Batch) -> Result<()>,
    ) -> Result<PlaylistDetails> {
        let mut playlist: Playlist = self.require(id)?;
        let mut batch = Batch::default();
        edit(self, &mut batch)?;
        if !batch.is_empty() {
            playlist.updated_at_ms = self.now_ms();
            batch.put(self, &playlist)?;
            self.save(batch)?;
        }
        self.playlist_details(id)
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::model::Recording;
    use crate::storage::DsotStore;
    use crate::sync::NodeId;

    #[test]
    fn playlists_are_edited_found_and_summed_up() {
        let mut store = DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap();
        let mut library = store.library();
        let songs = ["A", "B"].map(|title| Recording {
            duration_ms: Some(1000),
            ..Recording::new(title)
        });
        for song in &songs {
            library.put(song).unwrap();
        }
        let [a, b] = [songs[0].id, songs[1].id];
        let playlist = Playlist {
            description: Some("for the café".into()),
            ..Playlist::new("Morning", 1)
        };
        let id = playlist.id;
        library.create_playlist(&playlist, &[a]).unwrap();
        let details = library.add_to_playlist(id, &[b, a]).unwrap();
        assert!(details.playlist.updated_at_ms > 1);
        let last = details.items[2].id;
        let details = library.reorder_playlist_item(id, last, 0).unwrap();
        let order: Vec<_> = details.items.iter().map(|item| item.recording_id).collect();
        assert_eq!(order, [a, a, b]);
        assert_eq!(details.items[0].id, last);
        library.remove_playlist_item(id, last).unwrap();
        assert!(library.remove_playlist_item(id, last).is_err());
        assert!(library.add_to_playlist(id, &[id]).is_err());
        let listed = library.list_playlist_summaries().unwrap();
        assert_eq!(
            (listed[0].track_count, listed[0].total_duration_ms),
            (2, 2000)
        );
        assert_eq!(library.search("cafe").unwrap().playlists.len(), 1);
        library.delete::<Playlist>(id).unwrap();
        assert!(library.search("morning").unwrap().playlists.is_empty());
        assert!(library.playlist_details(id).is_err());
    }
}
