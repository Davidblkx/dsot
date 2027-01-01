//! Maps catalog entities into the library.
//!
//! All network access happens before the first write. Values missing upstream
//! never erase what is already stored.

use music_brainz::entities as mb;
use music_brainz::model::artist::ArtistCredit;
use music_brainz::model::release::{ReleaseMedia, ReleaseTrack};
use music_brainz::model::release_group::{
    ReleaseGroupSubType as SubType, ReleaseGroupType as MbType,
};

use super::MusicBrainzProvider;
use crate::catalog::text::year_of;
use crate::error::{DsotError, Result};
use crate::model::{
    Artist, ArtistAlias, EntityId, Mbid, Recording, Release, ReleaseGroup, ReleaseGroupType, Track,
};
use crate::storage::{DsotStore, LibraryService, MbidEntity};

/// Import an artist and its aliases.
pub async fn import_artist<P: MusicBrainzProvider>(
    store: &mut DsotStore,
    provider: &P,
    mbid: Mbid,
) -> Result<Artist> {
    let source = provider.artist(mbid).await?;
    let mut library = store.library();
    let artist = save_artist(&mut library, &source, Some(mbid))?;

    let known = library.aliases_of(artist.id)?;
    let mut names: Vec<_> = known.into_iter().map(|alias| alias.name).collect();
    for alias in source.aliases.unwrap_or_default() {
        if !names.contains(&alias.name) {
            library.put(&ArtistAlias::new(artist.id, &alias.name))?;
            names.push(alias.name);
        }
    }
    Ok(artist)
}

/// Import a release group, linking or creating its primary artist.
pub async fn import_release_group<P: MusicBrainzProvider>(
    store: &mut DsotStore,
    provider: &P,
    mbid: Mbid,
) -> Result<ReleaseGroup> {
    let source = provider.release_group(mbid).await?;
    let mut library = store.library();
    let artist = link_artist(&mut library, source.artists.as_deref(), "release group")?;
    save_release_group(&mut library, &source, Some(mbid), artist)
}

/// Import a release with its release group, artist, tracks and recordings.
pub async fn import_release<P: MusicBrainzProvider>(
    store: &mut DsotStore,
    provider: &P,
    mbid: Mbid,
) -> Result<Release> {
    let source = provider.release(mbid).await?;
    let group = source.release_group.as_ref().ok_or_else(|| {
        DsotError::MusicBrainzIncomplete("the release has no release group".to_string())
    })?;
    let mut library = store.library();
    let credits = group.artists.as_deref().or(source.artists.as_deref());
    let artist = link_artist(&mut library, credits, "release")?;
    let group = save_release_group(&mut library, group, None, artist)?;

    let media = source.media.as_deref().unwrap_or_default();
    let mut release = find(&library, &source.id, Some(mbid))?
        .unwrap_or_else(|| Release::new(group.id, &source.title));
    release.mbid = Some(parse_mbid(&source.id)?);
    release.release_group_id = group.id;
    release.title.clone_from(&source.title);
    refresh(&mut release.barcode, source.barcode.as_deref());
    refresh(&mut release.release_date, source.date.as_deref());
    refresh(&mut release.format, Some(&formats(media)));
    refresh(&mut release.country, source.country.as_deref());
    let labels = source.label_info.as_deref().unwrap_or_default();
    let label = labels.iter().find_map(|info| info.label.as_ref());
    refresh(&mut release.label, label.map(|label| label.name.as_str()));
    library.put(&release)?;

    save_tracks(&mut library, release.id, media)?;
    Ok(release)
}

pub async fn import_recording<P: MusicBrainzProvider>(
    store: &mut DsotStore,
    provider: &P,
    mbid: Mbid,
) -> Result<Recording> {
    let source = provider.recording(mbid).await?;
    save_recording(&mut store.library(), &source, Some(mbid), None)
}

fn parse_mbid(id: &str) -> Result<Mbid> {
    id.parse()
}

/// Find an entity by its current MBID, or by the requested one: MusicBrainz
/// answers with a different id after merging two entries.
fn find<E: MbidEntity>(
    library: &LibraryService<'_>,
    current: &str,
    requested: Option<Mbid>,
) -> Result<Option<E>> {
    if let Some(found) = library.find_by_mbid(parse_mbid(current)?)? {
        return Ok(Some(found));
    }
    requested.map_or(Ok(None), |mbid| library.find_by_mbid(mbid))
}

/// Replace a value unless upstream has none.
fn refresh(target: &mut Option<String>, value: Option<&str>) {
    if let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) {
        *target = Some(value.to_string());
    }
}

fn save_artist(
    library: &mut LibraryService<'_>,
    source: &mb::Artist,
    requested: Option<Mbid>,
) -> Result<Artist> {
    let mut artist =
        find(library, &source.id, requested)?.unwrap_or_else(|| Artist::new(&source.name));
    artist.mbid = Some(parse_mbid(&source.id)?);
    artist.name.clone_from(&source.name);
    refresh(&mut artist.sort_name, source.sort_name.as_deref());
    refresh(&mut artist.disambiguation, source.disambiguation.as_deref());
    library.put(&artist)?;
    Ok(artist)
}

/// Use the first credited artist, creating it from the credit if needed.
fn link_artist(
    library: &mut LibraryService<'_>,
    credits: Option<&[ArtistCredit]>,
    owner: &str,
) -> Result<EntityId> {
    let artist = credits
        .and_then(<[_]>::first)
        .and_then(|credit| credit.artist.as_ref())
        .ok_or_else(|| {
            DsotError::MusicBrainzIncomplete(format!("the {owner} has no artist credit"))
        })?;
    match library.find_by_mbid::<Artist>(parse_mbid(&artist.id)?)? {
        Some(existing) => Ok(existing.id),
        None => Ok(save_artist(library, artist, None)?.id),
    }
}

fn save_release_group(
    library: &mut LibraryService<'_>,
    source: &mb::ReleaseGroup,
    requested: Option<Mbid>,
    artist_id: EntityId,
) -> Result<ReleaseGroup> {
    let mut group = find(library, &source.id, requested)?
        .unwrap_or_else(|| ReleaseGroup::new(artist_id, &source.title));
    group.mbid = Some(parse_mbid(&source.id)?);
    group.artist_id = artist_id;
    group.title.clone_from(&source.title);
    group.primary_type = album_type(source).unwrap_or(group.primary_type);
    let year = source.date.as_deref().and_then(year_of);
    group.first_release_year = year.or(group.first_release_year);
    library.put(&group)?;
    Ok(group)
}

fn save_recording(
    library: &mut LibraryService<'_>,
    source: &mb::Recording,
    requested: Option<Mbid>,
    track_length: Option<u64>,
) -> Result<Recording> {
    let mut recording =
        find(library, &source.id, requested)?.unwrap_or_else(|| Recording::new(&source.title));
    recording.mbid = Some(parse_mbid(&source.id)?);
    recording.title.clone_from(&source.title);
    recording.duration_ms = source.length.or(recording.duration_ms).or(track_length);
    let isrc = source.isrcs.as_ref().and_then(|isrcs| isrcs.first());
    refresh(&mut recording.isrc, isrc.map(String::as_str));
    library.put(&recording)?;
    Ok(recording)
}

/// MusicBrainz calls a live album or a compilation an album too, and tells them
/// apart by a second type.
pub(crate) fn album_type(group: &mb::ReleaseGroup) -> Option<ReleaseGroupType> {
    let also = group.secondary_types.as_deref().unwrap_or_default();
    Some(match group.primary_type.as_ref()? {
        MbType::Album if also.iter().any(|x| matches!(x, SubType::Soundtrack)) => {
            ReleaseGroupType::Soundtrack
        }
        MbType::Album if also.iter().any(|x| matches!(x, SubType::Compilation)) => {
            ReleaseGroupType::Compilation
        }
        MbType::Album if also.iter().any(|x| matches!(x, SubType::Live)) => ReleaseGroupType::Live,
        MbType::Album => ReleaseGroupType::Album,
        MbType::Single => ReleaseGroupType::Single,
        MbType::EP => ReleaseGroupType::Ep,
        MbType::Broadcast => ReleaseGroupType::Broadcast,
        MbType::Other => ReleaseGroupType::Other,
        MbType::Unknown => return None,
    })
}

/// Distinct media formats, e.g. `CD + DVD`.
pub(crate) fn formats(media: &[ReleaseMedia]) -> String {
    let mut formats: Vec<&str> = Vec::new();
    for format in media.iter().filter_map(|medium| medium.format.as_deref()) {
        if !formats.contains(&format) {
            formats.push(format);
        }
    }
    formats.join(" + ")
}

/// Upstream position, or the place in the list when missing.
pub(crate) fn position(upstream: Option<i32>, index: usize) -> u32 {
    upstream
        .and_then(|position| u32::try_from(position).ok())
        .or_else(|| u32::try_from(index + 1).ok())
        .unwrap_or(u32::MAX)
}

fn save_tracks(
    library: &mut LibraryService<'_>,
    release_id: EntityId,
    media: &[ReleaseMedia],
) -> Result<()> {
    let existing = library.tracks_of(release_id)?;
    for (index, medium) in media.iter().enumerate() {
        let disc = position(medium.position, index);
        for (index, source) in medium.tracks.iter().flatten().enumerate() {
            let place = (disc, position(source.position, index));
            save_track(library, release_id, &existing, source, place)?;
        }
    }
    Ok(())
}

fn save_track(
    library: &mut LibraryService<'_>,
    release_id: EntityId,
    existing: &[Track],
    source: &ReleaseTrack,
    (disc, position): (u32, u32),
) -> Result<()> {
    let Some(recording) = &source.recording else {
        log::warn!("skipping track {} without a recording", source.id);
        return Ok(());
    };
    let recording = save_recording(library, recording, None, source.length)?;
    let mbid = parse_mbid(&source.id)?;
    let title = source.title.as_ref().unwrap_or(&recording.title);
    let mut track = existing
        .iter()
        .find(|track| track.mbid == Some(mbid))
        .or_else(|| {
            // A track added by hand, not yet anchored to MusicBrainz.
            existing.iter().find(|track| {
                track.mbid.is_none() && (track.disc_number, track.position) == (disc, position)
            })
        })
        .cloned()
        .unwrap_or_else(|| Track::new(release_id, recording.id, position, title));
    track.mbid = Some(mbid);
    track.recording_id = recording.id;
    track.disc_number = disc;
    track.position = position;
    track.title.clone_from(title);
    library.put(&track)
}
