//! MusicBrainz as a [`CatalogProvider`].

use music_brainz::entities as mb;
use music_brainz::model::artist::ArtistCredit;
use music_brainz::model::release::ReleaseMedia;

use super::text::{normalize, other_names, present, year_of};
use super::{
    CatalogArtist, CatalogArtistDetails, CatalogArtistQuery, CatalogArtistSummary, CatalogProvider,
    CatalogRecording, CatalogRelease, CatalogReleaseGroup, CatalogReleaseSummary,
    CatalogSearchQuery, CatalogTrack, MUSICBRAINZ,
};
use crate::error::{DsotError, Result};
use crate::files::BoxFuture;
use crate::model::Mbid;
use crate::musicbrainz::{LiveProvider, MusicBrainzProvider, album_type, formats, position};

/// Albums with more releases than this many pages are cut off.
const MAX_PAGES: u32 = 5;

#[derive(Debug, Clone, Copy)]
pub struct MusicBrainzCatalogProvider(LiveProvider);

impl MusicBrainzCatalogProvider {
    pub const fn new(provider: LiveProvider) -> Self {
        Self(provider)
    }
}

impl CatalogProvider for MusicBrainzCatalogProvider {
    fn name(&self) -> &str {
        MUSICBRAINZ
    }

    fn search_releases<'a>(
        &'a self,
        query: &'a CatalogSearchQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>> {
        Box::pin(async move {
            let mut search = mb::release::ReleaseSearch::for_query(&lucene_query(query));
            search.limit = query.limit.clamp(1, 100);
            let found = search.execute().await?.releases;
            Ok(found.into_iter().map(summary).collect())
        })
    }

    fn list_group_releases<'a>(
        &'a self,
        release_group: Mbid,
    ) -> BoxFuture<'a, Result<Vec<CatalogReleaseSummary>>> {
        Box::pin(group_releases(release_group.to_string()))
    }

    fn lookup_release<'a>(&'a self, external_id: &'a str) -> BoxFuture<'a, Result<CatalogRelease>> {
        Box::pin(async move { convert(self.0.release(external_id.parse()?).await?) })
    }

    fn search_artists<'a>(
        &'a self,
        query: &'a CatalogArtistQuery,
    ) -> BoxFuture<'a, Result<Vec<CatalogArtistSummary>>> {
        Box::pin(async move {
            let words = lucene_words(&query.name);
            let text = format!("artist:{words} OR alias:{words}");
            let mut search = mb::artist::ArtistSearch::for_query(&text);
            search.limit = query.limit.clamp(1, 100);
            let found = search.execute().await?.artists.into_iter();
            found.map(artist_summary).collect()
        })
    }

    fn lookup_artist<'a>(
        &'a self,
        external_id: &'a str,
    ) -> BoxFuture<'a, Result<CatalogArtistDetails>> {
        Box::pin(async move { artist_details(self.0.artist(external_id.parse()?).await?) })
    }
}

async fn group_releases(release_group: String) -> Result<Vec<CatalogReleaseSummary>> {
    let limit = music_brainz::MAX_PAGE;
    let mut found = Vec::new();
    for page in 0..MAX_PAGES {
        let offset = page * limit;
        let page = mb::Release::browse_release_group(&release_group, limit, offset).await?;
        let is_last = page.releases.is_empty() || offset + limit >= page.count;
        found.extend(page.releases.into_iter().map(summary));
        if is_last {
            break;
        }
    }
    Ok(found)
}

/// Matches any of the words, so extra ones such as "(Deluxe Edition)" only
/// make a result less relevant. Normalized text has no special characters.
fn lucene_query(query: &CatalogSearchQuery) -> String {
    let album = format!("release:{}", lucene_words(&query.album));
    match &query.artist {
        Some(artist) => format!("{album} AND artist:{}", lucene_words(artist)),
        None => album,
    }
}

fn lucene_words(text: &str) -> String {
    let words = normalize(text);
    let is_plain = words.chars().all(|c| c.is_alphanumeric() || c == ' ');
    if is_plain && !words.is_empty() {
        return format!("({words})");
    }
    let quoted: String = words.chars().filter(|c| !matches!(c, '"' | '\\')).collect();
    format!("\"{quoted}\"")
}

fn artist_summary(artist: mb::Artist) -> Result<CatalogArtistSummary> {
    Ok(CatalogArtistSummary {
        provider: MUSICBRAINZ.to_string(),
        mbid: Some(artist.id.parse()?),
        external_id: artist.id,
        name: artist.name,
        sort_name: present(artist.sort_name),
        disambiguation: present(artist.disambiguation),
    })
}

fn artist_details(artist: mb::Artist) -> Result<CatalogArtistDetails> {
    let aliases = artist.aliases.unwrap_or_default().into_iter();
    Ok(CatalogArtistDetails {
        provider: MUSICBRAINZ.to_string(),
        mbid: Some(artist.id.parse()?),
        external_id: artist.id,
        aliases: other_names(&artist.name, aliases.map(|alias| alias.name)),
        name: artist.name,
        sort_name: present(artist.sort_name),
        disambiguation: present(artist.disambiguation),
    })
}

fn summary(release: mb::Release) -> CatalogReleaseSummary {
    let counts = release.media.iter().flatten().map(|m| m.track_count);
    let count: Option<i32> = counts.sum();
    let format = release.media.as_deref().map(formats);
    let label = first_label(&release);
    let credits = release.artists.unwrap_or_default().into_iter();
    let artist = credits.map(|c| c.name + &c.joinphrase.unwrap_or_default());
    CatalogReleaseSummary {
        external_id: release.id,
        title: release.title,
        artist: present(Some(artist.collect())),
        release_date: present(release.date),
        track_count: count
            .and_then(|count| u32::try_from(count).ok())
            .filter(|count| *count > 0),
        country: present(release.country),
        format: present(format),
        label,
    }
}

fn first_label(release: &mb::Release) -> Option<String> {
    let labels = release.label_info.iter().flatten();
    let label = labels.filter_map(|info| info.label.as_ref()).next();
    present(label.map(|label| label.name.clone()))
}

fn convert(source: mb::Release) -> Result<CatalogRelease> {
    let incomplete = |what: &str| {
        DsotError::MusicBrainzIncomplete(format!("release {} has no {what}", source.id))
    };
    let group = source.release_group.as_ref();
    let group = group.ok_or_else(|| incomplete("release group"))?;
    let artist = first_artist(source.artists.as_deref())?;
    let artist = match artist {
        Some(artist) => artist,
        None => {
            first_artist(group.artists.as_deref())?.ok_or_else(|| incomplete("artist credit"))?
        }
    };
    let media = source.media.as_deref().unwrap_or_default();
    Ok(CatalogRelease {
        mbid: Some(source.id.parse()?),
        release_group: CatalogReleaseGroup {
            mbid: Some(group.id.parse()?),
            external_id: Some(group.id.clone()),
            title: group.title.clone(),
            primary_type: album_type(group),
            first_release_year: group.date.as_deref().and_then(year_of),
        },
        artist,
        release_date: present(source.date.clone()),
        barcode: present(source.barcode.clone()),
        format: present(Some(formats(media))),
        label: first_label(&source),
        country: present(source.country.clone()),
        tracks: tracks(media)?,
        title: source.title,
        external_id: source.id,
    })
}

fn first_artist(credits: Option<&[ArtistCredit]>) -> Result<Option<CatalogArtist>> {
    let first = credits.and_then(<[_]>::first);
    let Some(artist) = first.and_then(|credit| credit.artist.as_ref()) else {
        return Ok(None);
    };
    Ok(Some(CatalogArtist {
        mbid: Some(artist.id.parse()?),
        external_id: Some(artist.id.clone()),
        name: artist.name.clone(),
        sort_name: present(artist.sort_name.clone()),
        disambiguation: present(artist.disambiguation.clone()),
    }))
}

fn tracks(media: &[ReleaseMedia]) -> Result<Vec<CatalogTrack>> {
    let mut tracks = Vec::new();
    for (index, medium) in media.iter().enumerate() {
        let disc_number = position(medium.position, index);
        for (index, track) in medium.tracks.iter().flatten().enumerate() {
            let Some(recording) = &track.recording else {
                log::warn!("skipping track {} without a recording", track.id);
                continue;
            };
            let title = track.title.as_ref().unwrap_or(&recording.title);
            let mut isrcs = recording.isrcs.iter().flatten();
            tracks.push(CatalogTrack {
                mbid: Some(track.id.parse::<Mbid>()?),
                external_id: Some(track.id.clone()),
                disc_number,
                position: position(track.position, index),
                title: title.clone(),
                recording: CatalogRecording {
                    mbid: Some(recording.id.parse()?),
                    external_id: Some(recording.id.clone()),
                    title: recording.title.clone(),
                    artist: first_artist(recording.artists.as_deref())?,
                    duration_ms: recording.length.or(track.length),
                    isrc: isrcs.next().cloned(),
                },
            });
        }
    }
    Ok(tracks)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
