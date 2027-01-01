//! Links indexed files to the catalog, using only embedded tags.

use super::probe::AudioTags;
use crate::error::Result;
use crate::model::{
    Artist, AudioAsset, EntityId, InboxItem, InboxKind, Mbid, Recording, Release, ReleaseGroup,
    Track,
};
use crate::storage::LibraryService;

const UNKNOWN_ARTIST: &str = "Unknown Artist";

/// Find the recording a file contains, creating catalog entries as needed.
/// Returns `None` when the tags do not say what it is.
pub(super) fn link(
    library: &mut LibraryService<'_>,
    asset: &AudioAsset,
    tags: &AudioTags,
    file_name: &str,
) -> Result<Option<EntityId>> {
    if let Some(mbid) = tags.recording_mbid {
        if let Some(recording) = library.find_by_mbid::<Recording>(mbid)? {
            return Ok(Some(recording.id));
        }
    } else if let Some(isrc) = &tags.isrc
        && let Some(recording) = library.find_by_isrc(isrc)?
    {
        return Ok(Some(recording.id));
    }

    let title = match (&tags.title, tags.recording_mbid) {
        (Some(title), _) => title.clone(),
        (None, Some(_)) => file_name.to_string(),
        (None, None) => return Ok(None),
    };
    let (release, artist_id) = match (&tags.album, &tags.artist) {
        (Some(album), name) => {
            let release = find_or_create_release(library, tags, album)?;
            let artist = album_artist(library, &release)?;
            // Anyone else, such as a guest, is only known by the file's tag.
            let artist = match (artist, name) {
                (Some(artist), Some(name)) => {
                    is_artist(library, &artist, name, tags.artist_mbid)?.then_some(artist.id)
                }
                _ => None,
            };
            (Some(release), artist)
        }
        (None, Some(name)) => {
            let artist = find_or_create_artist(library, name, tags.artist_mbid)?;
            (None, Some(artist.id))
        }
        (None, None) => (None, None),
    };
    if let Some(release) = &release
        && let Some(recording) = find_on_release(library, release, tags, &title)?
    {
        return Ok(Some(recording));
    }

    let recording = Recording {
        mbid: tags.recording_mbid,
        isrc: tags.isrc.clone(),
        duration_ms: asset.duration_ms,
        artist_id,
        ..Recording::new(title.as_str())
    };
    library.put(&recording)?;
    if let Some(release) = release {
        let disc = tags.disc.unwrap_or(1);
        let position = match tags.track {
            Some(position) => position,
            None => next_position(library, &release, disc)?,
        };
        library.put(&Track {
            disc_number: disc,
            ..Track::new(release.id, recording.id, position, title)
        })?;
    }
    Ok(Some(recording.id))
}

/// Whether a tag means this artist. Ids of artists merged into it count too.
fn is_artist(
    library: &LibraryService<'_>,
    artist: &Artist,
    name: &str,
    mbid: Option<Mbid>,
) -> Result<bool> {
    if !library.is_artist_called(artist, name)? {
        return Ok(false);
    }
    if compatible(artist.mbid, mbid) {
        return Ok(true);
    }
    let merged = mbid.map_or(Ok(None), |mbid| library.find_artist_by_mbid(mbid))?;
    Ok(merged.is_some_and(|merged| merged.id == artist.id))
}

fn album_artist(library: &LibraryService<'_>, release: &Release) -> Result<Option<Artist>> {
    match library.get::<ReleaseGroup>(release.release_group_id)? {
        Some(group) => library.get(group.artist_id),
        None => Ok(None),
    }
}

/// Queue a file nothing is known about, once. Only its name is synced, not
/// where it is.
pub(super) fn queue_unknown(
    library: &mut LibraryService<'_>,
    asset: EntityId,
    file_name: &str,
) -> Result<bool> {
    let reference = format!("(asset {asset})");
    let known = library.list::<InboxItem>()?;
    if known
        .iter()
        .any(|item| item.kind == InboxKind::File && item.content.ends_with(&reference))
    {
        return Ok(false);
    }
    let content = format!("{file_name} {reference}");
    library.put(&InboxItem::new(InboxKind::File, content))?;
    Ok(true)
}

fn find_or_create_artist(
    library: &mut LibraryService<'_>,
    name: &str,
    mbid: Option<Mbid>,
) -> Result<Artist> {
    if let Some(mbid) = mbid
        && let Some(artist) = library.find_artist_by_mbid(mbid)?
    {
        return Ok(artist);
    }
    let mut named = library.artists_named(name)?.into_iter();
    if let Some(artist) = named.find(|artist| compatible(artist.mbid, mbid)) {
        return Ok(artist);
    }
    let artist = Artist {
        mbid,
        ..Artist::new(name)
    };
    library.put(&artist)?;
    Ok(artist)
}

fn find_or_create_release(
    library: &mut LibraryService<'_>,
    tags: &AudioTags,
    album: &str,
) -> Result<Release> {
    if let Some(mbid) = tags.release_mbid
        && let Some(release) = library.find_by_mbid(mbid)?
    {
        return Ok(release);
    }
    let group = find_or_create_group(library, tags, album)?;
    let mut releases = library.releases_of(group.id)?;
    releases.sort_by_key(Release::is_virtual);
    let mut releases = releases.into_iter();
    if let Some(release) =
        releases.find(|r| same(&r.title, album) && compatible(r.mbid, tags.release_mbid))
    {
        return Ok(release);
    }
    let release = Release {
        mbid: tags.release_mbid,
        release_date: tags.date.clone(),
        barcode: tags.barcode.clone(),
        label: tags.label.clone(),
        ..Release::new(group.id, album)
    };
    library.put(&release)?;
    Ok(release)
}

fn find_or_create_group(
    library: &mut LibraryService<'_>,
    tags: &AudioTags,
    album: &str,
) -> Result<ReleaseGroup> {
    let mbid = tags.release_group_mbid;
    if let Some(mbid) = mbid
        && let Some(group) = library.find_by_mbid(mbid)?
    {
        return Ok(group);
    }
    let (name, artist_mbid) = match (&tags.album_artist, &tags.artist) {
        (Some(name), _) => (name.as_str(), tags.album_artist_mbid),
        (None, Some(name)) => (name.as_str(), tags.artist_mbid),
        (None, None) => (UNKNOWN_ARTIST, None),
    };
    let artist = find_or_create_artist(library, name, artist_mbid)?;
    let mut groups = library.release_groups_of(artist.id)?.into_iter();
    if let Some(group) = groups.find(|g| same(&g.title, album) && compatible(g.mbid, mbid)) {
        return Ok(group);
    }
    let group = ReleaseGroup {
        mbid,
        ..ReleaseGroup::new(artist.id, album)
    };
    library.put(&group)?;
    Ok(group)
}

/// The recording of a track already in the catalog, for example from another
/// encoding of the same album.
fn find_on_release(
    library: &LibraryService<'_>,
    release: &Release,
    tags: &AudioTags,
    title: &str,
) -> Result<Option<EntityId>> {
    for track in library.tracks_of(release.id)? {
        let same_place = tags.track.is_none_or(|n| n == track.position)
            && tags.disc.is_none_or(|n| n == track.disc_number);
        if !same_place || !same(&track.title, title) {
            continue;
        }
        if let Some(recording) = library.get::<Recording>(track.recording_id)?
            && compatible(recording.mbid, tags.recording_mbid)
        {
            return Ok(Some(recording.id));
        }
    }
    Ok(None)
}

fn next_position(library: &LibraryService<'_>, release: &Release, disc: u32) -> Result<u32> {
    let tracks = library.tracks_of(release.id)?;
    let on_disc = tracks.iter().filter(|track| track.disc_number == disc);
    let last = on_disc.map(|track| track.position).max().unwrap_or(0);
    Ok(last.saturating_add(1))
}

pub(crate) fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Different MBIDs mean different entities, whatever their names.
pub(crate) fn compatible(a: Option<Mbid>, b: Option<Mbid>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}
