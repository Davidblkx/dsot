//! Stores releases from a catalog in the library.

use super::text::normalize;
use super::{CatalogArtist, CatalogRelease, CatalogTrack};
use crate::error::Result;
use crate::files::matcher::compatible;
use crate::model::{Artist, EntityId, Mbid, Recording, Release, ReleaseGroup, Track};
use crate::storage::{LibraryService, MbidEntity};

/// Library entries of a catalog release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedRelease {
    pub artist: Artist,
    pub release_group: ReleaseGroup,
    pub release: Release,
    /// In the order of [`CatalogRelease::tracks`].
    pub tracks: Vec<(Track, Recording)>,
}

/// Add a release with everything it refers to. Entries that are there already,
/// by MBID, by id at the provider or by name, are completed but keep the
/// values they have.
pub fn save_catalog_release(
    library: &mut LibraryService<'_>,
    provider: &str,
    source: &CatalogRelease,
) -> Result<PersistedRelease> {
    let mut saver = Saver { library, provider };
    let artist = saver.artist(&source.artist)?;
    let release_group = saver.group(source, artist.id)?;
    let release = saver.release(source, release_group.id)?;
    let mut existing = saver.library.tracks_of(release.id)?;
    let mut tracks = Vec::with_capacity(source.tracks.len());
    for track in &source.tracks {
        let known = saver.take_known(&mut existing, track)?;
        let recording = saver.recording(track, known.as_ref(), &artist)?;
        let track = saver.track(track, known, release.id, recording.id)?;
        tracks.push((track, recording));
    }
    Ok(PersistedRelease {
        artist,
        release_group,
        release,
        tracks,
    })
}

/// Set a value unless there is one.
fn fill<T: Clone>(target: &mut Option<T>, value: &Option<T>) {
    if target.is_none() {
        target.clone_from(value);
    }
}

fn same(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

/// Whether two values are known and equal, or known and different.
fn agree(a: Option<&String>, b: Option<&String>) -> Option<bool> {
    Some(normalize(a?) == normalize(b?))
}

struct Saver<'a, 'b> {
    library: &'a mut LibraryService<'b>,
    provider: &'a str,
}

impl Saver<'_, '_> {
    fn find<E: MbidEntity>(
        &self,
        mbid: Option<Mbid>,
        external_id: Option<&String>,
    ) -> Result<Option<E>> {
        if let Some(mbid) = mbid
            && let Some(found) = self.library.find_by_mbid(mbid)?
        {
            return Ok(Some(found));
        }
        external_id.map_or(Ok(None), |id| {
            self.library.find_by_external_id(self.provider, id)
        })
    }

    /// Store an entity together with its id at the provider.
    fn put<E: MbidEntity>(&mut self, entity: &E, external_id: Option<&String>) -> Result<()> {
        self.library.put(entity)?;
        if let Some(external_id) = external_id.filter(|id| !id.trim().is_empty()) {
            let (id, provider) = (entity.id(), self.provider);
            self.library
                .register_external_id(E::KIND, id, provider, external_id)?;
        }
        Ok(())
    }

    /// Whether the provider knows an entity of the same name as another one.
    fn is_other<E: MbidEntity>(&self, entity: &E, external_id: Option<&String>) -> Result<bool> {
        let Some(external_id) = external_id else {
            return Ok(false);
        };
        let ids = self.library.external_ids_of(&E::KIND, entity.id())?;
        let mut here = ids.iter().filter(|id| id.provider == self.provider);
        Ok(here.clone().count() > 0 && here.all(|id| id.external_id != external_id.trim()))
    }

    fn artist(&mut self, source: &CatalogArtist) -> Result<Artist> {
        let external_id = source.external_id.as_ref();
        let mut found = self.find::<Artist>(source.mbid, external_id)?;
        if found.is_none() {
            for artist in self.library.artists_named(&source.name)? {
                if compatible(artist.mbid, source.mbid) && !self.is_other(&artist, external_id)? {
                    found = Some(artist);
                    break;
                }
            }
        }
        let mut artist = found.unwrap_or_else(|| Artist::new(&source.name));
        fill(&mut artist.mbid, &source.mbid);
        fill(&mut artist.sort_name, &source.sort_name);
        fill(&mut artist.disambiguation, &source.disambiguation);
        self.put(&artist, external_id)?;
        Ok(artist)
    }

    fn group(&mut self, source: &CatalogRelease, artist: EntityId) -> Result<ReleaseGroup> {
        let source = &source.release_group;
        let external_id = source.external_id.as_ref();
        let mut found = self.find::<ReleaseGroup>(source.mbid, external_id)?;
        if found.is_none() {
            for group in self.library.release_groups_of(artist)? {
                if compatible(group.mbid, source.mbid)
                    && same(&group.title, &source.title)
                    && !self.is_other(&group, external_id)?
                {
                    found = Some(group);
                    break;
                }
            }
        }
        let is_new = found.is_none();
        let mut group = found.unwrap_or_else(|| ReleaseGroup::new(artist, &source.title));
        fill(&mut group.mbid, &source.mbid);
        fill(&mut group.first_release_year, &source.first_release_year);
        if let Some(primary) = &source.primary_type
            && (is_new || group.primary_type == Default::default())
        {
            group.primary_type.clone_from(primary);
        }
        self.put(&group, external_id)?;
        Ok(group)
    }

    fn release(&mut self, source: &CatalogRelease, group: EntityId) -> Result<Release> {
        let external_id = Some(&source.external_id);
        let mut found = self.find::<Release>(source.mbid, external_id)?;
        if found.is_none() {
            for release in self.library.releases_of(group)? {
                if self.is_same_release(&release, source)? {
                    found = Some(release);
                    break;
                }
            }
        }
        let mut release = found.unwrap_or_else(|| Release::new(group, &source.title));
        fill(&mut release.mbid, &source.mbid);
        fill(&mut release.barcode, &source.barcode);
        fill(&mut release.release_date, &source.release_date);
        fill(&mut release.format, &source.format);
        fill(&mut release.label, &source.label);
        fill(&mut release.country, &source.country);
        self.put(&release, external_id)?;
        Ok(release)
    }

    /// Whether a release of the same album is the wanted one. Another catalog
    /// may well mean another edition, so its releases need the same barcode.
    fn is_same_release(&self, release: &Release, source: &CatalogRelease) -> Result<bool> {
        if !compatible(release.mbid, source.mbid)
            || !same(&release.title, &source.title)
            || self.is_other(release, Some(&source.external_id))?
        {
            return Ok(false);
        }
        if let Some(agrees) = agree(release.barcode.as_ref(), source.barcode.as_ref()) {
            return Ok(agrees);
        }
        let ids = self.library.external_ids_of(&Release::KIND, release.id)?;
        let is_elsewhere = ids.iter().any(|id| id.provider != self.provider);
        Ok(!is_elsewhere && (release.mbid.is_none() || source.mbid.is_some()))
    }

    /// The entry for a track: the same one, or one in its place.
    fn take_known(
        &self,
        existing: &mut Vec<Track>,
        source: &CatalogTrack,
    ) -> Result<Option<Track>> {
        let place = (source.disc_number, source.position);
        let known = self.find::<Track>(source.mbid, source.external_id.as_ref())?;
        let known = known.map(|track| track.id);
        let mut index = existing.iter().position(|track| Some(track.id) == known);
        if index.is_none() {
            index = existing.iter().position(|track| {
                compatible(track.mbid, source.mbid) && (track.disc_number, track.position) == place
            });
        }
        Ok(index.map(|index| existing.swap_remove(index)))
    }

    fn recording(
        &mut self,
        track: &CatalogTrack,
        known: Option<&Track>,
        release_artist: &Artist,
    ) -> Result<Recording> {
        let source = &track.recording;
        let mut found = self.find::<Recording>(source.mbid, source.external_id.as_ref())?;
        if found.is_none()
            && let Some(known) = known
            && (same(&known.title, &track.title) || same(&known.title, &source.title))
        {
            found = self.library.get(known.recording_id)?;
            found = found.filter(|recording: &Recording| compatible(recording.mbid, source.mbid));
        }
        if found.is_none()
            && let Some(isrc) = &source.isrc
        {
            found = self.library.find_by_isrc(isrc)?;
            found = found.filter(|recording| {
                compatible(recording.mbid, source.mbid) && same(&recording.title, &source.title)
            });
        }
        let mut recording = found.unwrap_or_else(|| Recording::new(&source.title));
        fill(&mut recording.mbid, &source.mbid);
        fill(&mut recording.duration_ms, &source.duration_ms);
        fill(&mut recording.isrc, &source.isrc);
        if recording.artist_id.is_none() {
            recording.artist_id = Some(match &source.artist {
                Some(artist) => self.artist(artist)?.id,
                None => release_artist.id,
            });
        }
        self.put(&recording, source.external_id.as_ref())?;
        Ok(recording)
    }

    fn track(
        &mut self,
        source: &CatalogTrack,
        known: Option<Track>,
        release: EntityId,
        recording: EntityId,
    ) -> Result<Track> {
        let is_other = known
            .as_ref()
            .is_some_and(|track| track.recording_id != recording);
        let mut track =
            known.unwrap_or_else(|| Track::new(release, recording, source.position, &source.title));
        fill(&mut track.mbid, &source.mbid);
        if is_other {
            track.title.clone_from(&source.title);
        }
        track.recording_id = recording;
        track.disc_number = source.disc_number;
        track.position = source.position;
        self.put(&track, source.external_id.as_ref())?;
        Ok(track)
    }
}
