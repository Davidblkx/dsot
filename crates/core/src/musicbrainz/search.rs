//! Catalog search, reduced to what is needed to pick an entry to import.

use music_brainz::entities as mb;
use music_brainz::model::artist::ArtistCredit;
use serde::Serialize;

use super::LiveProvider;
use crate::error::Result;

/// Entity types that can be searched and imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogKind {
    Artist,
    ReleaseGroup,
    Release,
    Recording,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchHit {
    pub mbid: String,
    /// Artist name or title.
    pub name: String,
    /// Credited artist, for everything but artists.
    pub artist: Option<String>,
    /// Disambiguation or date, whichever helps to tell entries apart.
    pub detail: Option<String>,
    /// Match quality from 0 to 100.
    pub score: Option<u32>,
}

/// Search MusicBrainz by name or title.
pub async fn search(
    _provider: &LiveProvider, // proves the User-Agent is configured
    kind: CatalogKind,
    query: &str,
    limit: u32,
) -> Result<Vec<SearchHit>> {
    let limit = limit.clamp(1, 100);
    Ok(match kind {
        CatalogKind::Artist => {
            let mut search = mb::Artist::search();
            let result = search.artist(query).limit(limit).build().execute().await?;
            result.artists.into_iter().map(artist_hit).collect()
        }
        CatalogKind::ReleaseGroup => {
            let mut search = mb::ReleaseGroup::search();
            let search = search.releasegroup(query).limit(limit).build();
            let found = search.execute().await?.release_groups;
            found.into_iter().map(release_group_hit).collect()
        }
        CatalogKind::Release => {
            let mut search = mb::Release::search();
            let result = search.release(query).limit(limit).build().execute().await?;
            result.releases.into_iter().map(release_hit).collect()
        }
        CatalogKind::Recording => {
            let mut search = mb::Recording::search();
            let search = search.recording(query).limit(limit).build();
            let found = search.execute().await?.recordings;
            found.into_iter().map(recording_hit).collect()
        }
    })
}

fn credit(credits: Option<Vec<ArtistCredit>>) -> Option<String> {
    let text: String = credits?
        .into_iter()
        .map(|credit| credit.name + &credit.joinphrase.unwrap_or_default())
        .collect();
    present(Some(text))
}

fn present(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}

fn artist_hit(artist: mb::Artist) -> SearchHit {
    SearchHit {
        mbid: artist.id,
        name: artist.name,
        artist: None,
        detail: present(artist.disambiguation),
        score: artist.score,
    }
}

fn release_group_hit(group: mb::ReleaseGroup) -> SearchHit {
    SearchHit {
        mbid: group.id,
        name: group.title,
        artist: credit(group.artists),
        detail: present(group.disambiguation).or_else(|| present(group.date)),
        score: group.score,
    }
}

fn release_hit(release: mb::Release) -> SearchHit {
    SearchHit {
        mbid: release.id,
        name: release.title,
        artist: credit(release.artists),
        detail: present(release.date),
        score: release.score,
    }
}

fn recording_hit(recording: mb::Recording) -> SearchHit {
    SearchHit {
        mbid: recording.id,
        name: recording.title,
        artist: credit(recording.artists),
        detail: present(recording.disambiguation).or_else(|| present(recording.first_release_date)),
        score: recording.score,
    }
}
