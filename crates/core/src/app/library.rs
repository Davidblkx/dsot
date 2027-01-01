//! Artists, release groups, releases, recordings and tracks.

use super::library_types::{
    ArtistDetails, ArtistInput, ArtistPatch, RecordingDetails, RecordingInput, ReleaseDetails,
    ReleaseFilter, ReleaseGroupDetails, ReleaseGroupInput, ReleaseInput, TrackDetails, TrackInput,
};
use super::{App, optional, required};
use crate::error::Result;
use crate::model::{
    Artist, ArtistAlias, EntityId, EntityKind, Recording, Release, ReleaseGroup, Track,
};
use crate::storage::{LibraryEntity, LibraryService, SearchResults};

impl App {
    pub async fn search(&self, query: String) -> Result<SearchResults> {
        self.library(move |library| library.search(&query)).await
    }

    /// Every entity of a kind.
    pub async fn list<E: LibraryEntity + Send + 'static>(&self) -> Result<Vec<E>> {
        self.library(|library| library.list()).await
    }

    pub async fn delete<E: LibraryEntity>(&self, id: EntityId) -> Result<()> {
        self.library(move |library| library.delete::<E>(id)).await
    }

    /// Save a new entity and return it.
    async fn add<E: LibraryEntity + Send + 'static>(
        &self,
        build: impl FnOnce(&LibraryService<'_>) -> Result<E> + Send + 'static,
    ) -> Result<E> {
        self.library(move |library| {
            let entity = build(library)?;
            library.put(&entity)?;
            Ok(entity)
        })
        .await
    }

    pub async fn artist(&self, id: EntityId) -> Result<ArtistDetails> {
        self.library(move |library| {
            Ok(ArtistDetails {
                artist: library.require(id)?,
                aliases: library.aliases_of(id)?,
                release_groups: library.release_groups_of(id)?,
                discography: library.artist_discography(id)?,
            })
        })
        .await
    }

    pub async fn create_artist(&self, input: ArtistInput) -> Result<Artist> {
        let artist = Artist {
            sort_name: optional(input.sort_name),
            disambiguation: optional(input.disambiguation),
            mbid: input.mbid,
            ..Artist::new(required("the name", &input.name)?)
        };
        self.add(|_| Ok(artist)).await
    }

    pub async fn update_artist(&self, id: EntityId, patch: ArtistPatch) -> Result<Artist> {
        let name = patch.name.map(|name| required("the name", &name));
        let name = name.transpose()?;
        self.add(move |library| {
            let mut artist: Artist = library.require(id)?;
            artist.name = name.unwrap_or(artist.name);
            if patch.sort_name.is_some() {
                artist.sort_name = optional(patch.sort_name);
            }
            if patch.disambiguation.is_some() {
                artist.disambiguation = optional(patch.disambiguation);
            }
            artist.mbid = patch.mbid.or(artist.mbid);
            Ok(artist)
        })
        .await
    }

    pub async fn add_artist_alias(&self, artist: EntityId, name: String) -> Result<ArtistAlias> {
        let name = required("the name", &name)?;
        self.add(move |library| {
            library.require::<Artist>(artist)?;
            Ok(ArtistAlias::new(artist, name))
        })
        .await
    }

    /// Those of an artist, or all of them.
    pub async fn release_groups(&self, artist: Option<EntityId>) -> Result<Vec<ReleaseGroup>> {
        self.library(move |library| match artist {
            Some(id) => library.release_groups_of(id),
            None => library.list(),
        })
        .await
    }

    pub async fn release_group(&self, id: EntityId) -> Result<ReleaseGroupDetails> {
        self.library(move |library| {
            let release_group: ReleaseGroup = library.require(id)?;
            let album = library.album(id)?;
            Ok(ReleaseGroupDetails {
                artist: library.get(release_group.artist_id)?,
                releases: library.editions_of(id)?,
                effective_release_id: album.as_ref().and_then(|a| a.effective_release_id),
                effective_year: album.and_then(|album| album.effective_year),
                composers: library.composers_of(id)?,
                contributors: library.contributors_of(id)?,
                release_group,
            })
        })
        .await
    }

    pub async fn create_release_group(&self, input: ReleaseGroupInput) -> Result<ReleaseGroup> {
        let title = required("the title", &input.title)?;
        self.add(move |library| {
            library.require::<Artist>(input.artist_id)?;
            Ok(ReleaseGroup {
                primary_type: input.primary_type,
                mbid: input.mbid,
                ..ReleaseGroup::new(input.artist_id, title)
            })
        })
        .await
    }

    pub async fn releases(&self, filter: ReleaseFilter) -> Result<Vec<Release>> {
        self.library(move |library| {
            let mut releases = match (filter.release_group, filter.artist) {
                (Some(group), _) => library.releases_of(group)?,
                (None, None) => library.list()?,
                (None, Some(artist)) => {
                    let mut releases = Vec::new();
                    for group in library.release_groups_of(artist)? {
                        releases.extend(library.releases_of(group.id)?);
                    }
                    releases.sort_by(|a, b| a.release_date.cmp(&b.release_date));
                    releases
                }
            };
            if let (Some(_), Some(artist)) = (filter.release_group, filter.artist) {
                let groups = library.release_groups_of(artist)?;
                releases.retain(|r| groups.iter().any(|group| group.id == r.release_group_id));
            }
            Ok(releases)
        })
        .await
    }

    pub async fn release(&self, id: EntityId) -> Result<ReleaseDetails> {
        self.library(move |library| {
            let release: Release = library.require(id)?;
            let release_group: Option<ReleaseGroup> = library.get(release.release_group_id)?;
            let artist = match &release_group {
                Some(group) => library.get::<Artist>(group.artist_id)?,
                None => None,
            };
            let tracks = library.tracks_of(id)?.into_iter();
            let tracks = tracks.map(|track| describe_track(library, track, artist.as_ref()));
            let source = release.derived_from_release_id;
            Ok(ReleaseDetails {
                tracks: tracks.collect::<Result<_>>()?,
                external_ids: library.external_ids_of(&EntityKind::Release, id)?,
                editions: library.editions_of(release.release_group_id)?,
                derived_from: source.map_or(Ok(None), |source| library.get(source))?,
                composers: library.composers_of(release.release_group_id)?,
                contributors: library.contributors_of(release.release_group_id)?,
                release,
                release_group,
                artist,
            })
        })
        .await
    }

    pub async fn create_release(&self, input: ReleaseInput) -> Result<Release> {
        let title = required("the title", &input.title)?;
        self.add(move |library| {
            library.require::<ReleaseGroup>(input.release_group_id)?;
            Ok(Release {
                release_date: optional(input.release_date),
                format: optional(input.format),
                label: optional(input.label),
                barcode: optional(input.barcode),
                mbid: input.mbid,
                ..Release::new(input.release_group_id, title)
            })
        })
        .await
    }

    pub async fn recording(&self, id: EntityId) -> Result<RecordingDetails> {
        self.library(move |library| {
            let recording: Recording = library.require(id)?;
            let mut releases: Vec<Release> = Vec::new();
            for track in library.tracks_with(id)? {
                if releases
                    .iter()
                    .all(|release| release.id != track.release_id)
                {
                    releases.extend(library.get(track.release_id)?);
                }
            }
            let artist = recording.artist_id.map(|id| library.get(id)).transpose()?;
            Ok(RecordingDetails {
                artist: artist.flatten(),
                playable_asset_id: library.playable_asset_of(id)?,
                recording,
                releases,
            })
        })
        .await
    }

    pub async fn create_recording(&self, input: RecordingInput) -> Result<Recording> {
        let title = required("the title", &input.title)?;
        self.add(move |library| {
            if let Some(artist) = input.artist_id {
                library.require::<Artist>(artist)?;
            }
            Ok(Recording {
                artist_id: input.artist_id,
                duration_ms: input.duration_ms,
                isrc: optional(input.isrc),
                mbid: input.mbid,
                ..Recording::new(title)
            })
        })
        .await
    }

    /// Those of a release, or all of them.
    pub async fn tracks(&self, release: Option<EntityId>) -> Result<Vec<Track>> {
        self.library(move |library| match release {
            Some(id) => library.tracks_of(id),
            None => library.list(),
        })
        .await
    }

    pub async fn create_track(&self, input: TrackInput) -> Result<Track> {
        self.add(move |library| {
            library.require::<Release>(input.release_id)?;
            let recording: Recording = library.require(input.recording_id)?;
            let title = optional(input.title).unwrap_or(recording.title);
            Ok(Track {
                disc_number: input.disc_number.unwrap_or(1),
                mbid: input.mbid,
                ..Track::new(input.release_id, input.recording_id, input.position, title)
            })
        })
        .await
    }
}

pub(super) fn describe_track(
    library: &LibraryService<'_>,
    track: Track,
    release_artist: Option<&Artist>,
) -> Result<TrackDetails> {
    let recording: Option<Recording> = library.get(track.recording_id)?;
    let artist_id = recording.as_ref().and_then(|recording| recording.artist_id);
    let artist = match artist_id {
        Some(id) if release_artist.is_none_or(|artist| artist.id != id) => {
            library.get::<Artist>(id)?.map(|artist| artist.name)
        }
        _ => None,
    };
    Ok(TrackDetails {
        duration_ms: recording.and_then(|recording| recording.duration_ms),
        playable_asset_id: library.playable_asset_of(track.recording_id)?,
        artist,
        track,
    })
}
