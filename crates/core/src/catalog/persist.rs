//! Stores releases from a catalog in the library.

use super::text::normalize;
use super::{CatalogArtist, CatalogRelease, CatalogTrack};
use crate::error::Result;
use crate::files::matcher::compatible;
use crate::model::{Artist, EntityId, Mbid, Recording, Release, ReleaseGroup, Track};
use crate::storage::LibraryService;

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
/// by MBID or by name, are completed but keep the values they have.
pub fn save_catalog_release(
    library: &mut LibraryService<'_>,
    source: &CatalogRelease,
) -> Result<PersistedRelease> {
    let artist = save_artist(library, &source.artist)?;
    let release_group = save_group(library, source, artist.id)?;
    let release = save_release(library, source, release_group.id)?;
    let mut existing = library.tracks_of(release.id)?;
    let mut tracks = Vec::with_capacity(source.tracks.len());
    for track in &source.tracks {
        let known = take_known(&mut existing, track);
        let recording = save_recording(library, track, known.as_ref(), &artist)?;
        let track = save_track(library, track, known, release.id, recording.id)?;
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

fn save_artist(library: &mut LibraryService<'_>, source: &CatalogArtist) -> Result<Artist> {
    let mut found = find::<Artist>(library, source.mbid)?;
    if found.is_none() {
        let mut named = library.artists_named(&source.name)?.into_iter();
        found = named.find(|artist| compatible(artist.mbid, source.mbid));
    }
    let mut artist = found.unwrap_or_else(|| Artist::new(&source.name));
    fill(&mut artist.mbid, &source.mbid);
    fill(&mut artist.sort_name, &source.sort_name);
    fill(&mut artist.disambiguation, &source.disambiguation);
    library.put(&artist)?;
    Ok(artist)
}

fn find<E: crate::storage::MbidEntity>(
    library: &LibraryService<'_>,
    mbid: Option<Mbid>,
) -> Result<Option<E>> {
    mbid.map_or(Ok(None), |mbid| library.find_by_mbid(mbid))
}

fn save_group(
    library: &mut LibraryService<'_>,
    source: &CatalogRelease,
    artist: EntityId,
) -> Result<ReleaseGroup> {
    let source = &source.release_group;
    let mut found = find::<ReleaseGroup>(library, source.mbid)?;
    if found.is_none() {
        let mut groups = library.release_groups_of(artist)?.into_iter();
        found = groups.find(|g| compatible(g.mbid, source.mbid) && same(&g.title, &source.title));
    }
    let is_new = found.is_none();
    let mut group = found.unwrap_or_else(|| ReleaseGroup::new(artist, &source.title));
    fill(&mut group.mbid, &source.mbid);
    if let Some(primary) = &source.primary_type
        && (is_new || group.primary_type == Default::default())
    {
        group.primary_type.clone_from(primary);
    }
    library.put(&group)?;
    Ok(group)
}

fn save_release(
    library: &mut LibraryService<'_>,
    source: &CatalogRelease,
    group: EntityId,
) -> Result<Release> {
    let mut found = find::<Release>(library, source.mbid)?;
    if found.is_none() {
        let mut releases = library.releases_of(group)?.into_iter();
        found = releases.find(|r| compatible(r.mbid, source.mbid) && same(&r.title, &source.title));
    }
    let mut release = found.unwrap_or_else(|| Release::new(group, &source.title));
    fill(&mut release.mbid, &source.mbid);
    fill(&mut release.barcode, &source.barcode);
    fill(&mut release.release_date, &source.release_date);
    fill(&mut release.format, &source.format);
    fill(&mut release.label, &source.label);
    library.put(&release)?;
    Ok(release)
}

/// The entry for a track: the same one, or one in its place added by hand or
/// from file tags.
fn take_known(existing: &mut Vec<Track>, source: &CatalogTrack) -> Option<Track> {
    let place = (source.disc_number, source.position);
    let by_mbid = |t: &Track| t.mbid.is_some() && t.mbid == source.mbid;
    let by_place =
        |t: &Track| compatible(t.mbid, source.mbid) && (t.disc_number, t.position) == place;
    let index = existing.iter().position(by_mbid);
    let index = index.or_else(|| existing.iter().position(by_place))?;
    Some(existing.swap_remove(index))
}

fn save_recording(
    library: &mut LibraryService<'_>,
    track: &CatalogTrack,
    known: Option<&Track>,
    release_artist: &Artist,
) -> Result<Recording> {
    let source = &track.recording;
    let mut found = find::<Recording>(library, source.mbid)?;
    if found.is_none()
        && let Some(known) = known
        && (same(&known.title, &track.title) || same(&known.title, &source.title))
    {
        found = library.get(known.recording_id)?;
        found = found.filter(|recording: &Recording| compatible(recording.mbid, source.mbid));
    }
    if found.is_none()
        && let Some(isrc) = &source.isrc
    {
        found = library.find_by_isrc(isrc)?;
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
            Some(artist) => save_artist(library, artist)?.id,
            None => release_artist.id,
        });
    }
    library.put(&recording)?;
    Ok(recording)
}

fn save_track(
    library: &mut LibraryService<'_>,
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
    library.put(&track)?;
    Ok(track)
}
