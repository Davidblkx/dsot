//! Finds the recordings for the tracks of another edition.

use std::collections::HashSet;

use super::{MatchConfidence, SIMILAR, TrackMatchSuggestion};
use crate::catalog::CatalogTrack;
use crate::catalog::text::{names_edition, normalize, plain_title, similarity};
use crate::model::{EntityId, Mbid};

/// Recordings of one title that differ by more than this are other takes.
const SAME_LENGTH_MS: u64 = 15_000;
/// Words that tell apart recordings of the same piece.
const TAKES: &[&str] = &[
    "acoustic",
    "alternate",
    "demo",
    "instrumental",
    "live",
    "remix",
];

/// A track that there are files for.
pub(super) struct SourceTrack {
    pub recording_id: EntityId,
    pub mbid: Option<Mbid>,
    pub title: String,
    pub duration_ms: Option<u64>,
}

/// How well two tracks match; less is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    SameRecording,
    SameTitle { difference_ms: u64 },
    SimilarTitle { difference_ms: u64 },
}

/// One suggestion per track. The best pairs are chosen first, and a recording
/// is only used twice if the catalog says so.
pub(super) fn suggest(
    tracks: &[CatalogTrack],
    source: &[SourceTrack],
) -> Vec<TrackMatchSuggestion> {
    let mut pairs = Vec::new();
    for (to, track) in tracks.iter().enumerate() {
        for (from, source) in source.iter().enumerate() {
            pairs.extend(rank(track, source).map(|rank| (rank, to, from)));
        }
    }
    pairs.sort_unstable();
    let mut chosen = vec![None; tracks.len()];
    let mut used = HashSet::new();
    for (rank, to, from) in pairs {
        if chosen[to].is_some() {
            continue;
        }
        if used.insert(from) || rank == Rank::SameRecording {
            chosen[to] = Some((rank, source[from].recording_id));
        }
    }
    let suggestions = tracks.iter().zip(chosen);
    let suggestions = suggestions.map(|(track, chosen)| TrackMatchSuggestion {
        catalog_track: track.clone(),
        suggested_recording_id: chosen.map(|(_, id)| id),
        confidence: chosen.map_or(MatchConfidence::Unmatched, |(rank, _)| confidence(rank)),
    });
    suggestions.collect()
}

const fn confidence(rank: Rank) -> MatchConfidence {
    match rank {
        Rank::SameRecording => MatchConfidence::Exact,
        Rank::SameTitle { difference_ms } if difference_ms <= SAME_LENGTH_MS => {
            MatchConfidence::Exact
        }
        _ => MatchConfidence::Likely,
    }
}

fn rank(track: &CatalogTrack, source: &SourceTrack) -> Option<Rank> {
    if track.recording.mbid.is_some() && track.recording.mbid == source.mbid {
        return Some(Rank::SameRecording);
    }
    // An unknown length is no reason to doubt, but a known one is better.
    let lengths = track.recording.duration_ms.zip(source.duration_ms);
    let difference_ms = lengths.map_or(SAME_LENGTH_MS, |(a, b)| a.abs_diff(b));
    let title = normalize(&track.title);
    if title == normalize(&source.title) {
        return Some(Rank::SameTitle { difference_ms });
    }
    is_similar(&track.title, &source.title).then_some(Rank::SimilarTitle { difference_ms })
}

fn is_similar(a: &str, b: &str) -> bool {
    let (whole_a, whole_b) = (normalize(a), normalize(b));
    if takes(&whole_a) != takes(&whole_b) {
        return false;
    }
    let (short_a, short_b) = (plain_title(a), plain_title(b));
    let (plain_a, plain_b) = (normalize(short_a), normalize(short_b));
    if plain_a != plain_b {
        return numbers(&plain_a) == numbers(&plain_b) && similarity(&plain_a, &plain_b) >= SIMILAR;
    }
    // If something is added to both of them, it can be what tells them apart.
    let is_plain = plain_a == whole_a || plain_b == whole_b;
    is_plain || names_edition(&a[short_a.len()..]) || names_edition(&b[short_b.len()..])
}

fn takes(title: &str) -> Vec<&str> {
    let words = title.split(' ');
    words.filter(|word| TAKES.contains(word)).collect()
}

/// Two movements can have nearly the same title, such as `Nocturne No. 1`.
fn numbers(title: &str) -> Vec<&str> {
    let is_roman = |word: &str| word.bytes().all(|b| matches!(b, b'i' | b'v' | b'x'));
    let is_number = |word: &str| word.bytes().any(|b| b.is_ascii_digit()) || is_roman(word);
    title.split(' ').filter(|word| is_number(word)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::CatalogRecording;

    fn track(title: &str, seconds: u64) -> CatalogTrack {
        CatalogTrack {
            title: title.into(),
            recording: CatalogRecording {
                title: title.into(),
                duration_ms: Some(seconds * 1000),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn source(title: &str, seconds: u64) -> SourceTrack {
        SourceTrack {
            recording_id: EntityId::new(),
            mbid: None,
            title: title.into(),
            duration_ms: Some(seconds * 1000),
        }
    }

    /// Which source each track gets, and how sure that is.
    fn matched(
        tracks: &[CatalogTrack],
        source: &[SourceTrack],
    ) -> Vec<(Option<usize>, MatchConfidence)> {
        let index = |id| source.iter().position(|source| source.recording_id == id);
        let found = suggest(tracks, source).into_iter();
        let found = found.map(|x| (x.suggested_recording_id.and_then(index), x.confidence));
        found.collect()
    }

    use MatchConfidence::{Exact, Likely, Unmatched};

    #[test]
    fn studio_takes_win_over_others() {
        let tracks = [track("So What", 565), track("Flamenco Sketches", 566)];
        let sources = [
            source("So What", 1_520),
            source("Flamenco Sketches (alternate take)", 566),
            source("so what", 563),
            source("Flamenco Sketches (2009 Remaster)", 567),
        ];
        let expected = [(Some(2), Exact), (Some(3), Likely)];
        assert_eq!(matched(&tracks, &sources), expected);
        // The long one is all there is.
        let expected = [(Some(0), Likely), (None, Unmatched)];
        assert_eq!(matched(&tracks, &sources[..2]), expected);
    }

    #[test]
    fn the_same_recording_matches_whatever_its_title() {
        let mbid = Some(Mbid::from_uuid(uuid::Uuid::from_u128(7)));
        let mut reprise = track("Reprise", 1);
        reprise.recording.mbid = mbid;
        let mut theme = source("Theme", 300);
        theme.mbid = mbid;
        let tracks = [reprise.clone(), track("Theme", 300), reprise];
        let expected = [(Some(0), Exact), (None, Unmatched), (Some(0), Exact)];
        assert_eq!(matched(&tracks, &[theme]), expected);
    }

    #[test]
    fn equal_titles_are_told_apart_by_length() {
        let tracks = [track("Intro", 60), track("Intro", 20)];
        let sources = [source("Intro", 21), source("Intro", 61)];
        let expected = [(Some(1), Exact), (Some(0), Exact)];
        assert_eq!(matched(&tracks, &sources), expected);
    }

    #[test]
    fn movements_are_not_mixed_up() {
        for (a, b, similar) in [
            ("Nocturne No. 1", "Nocturne No. 2", false),
            ("Sonata: I. Allegro", "Sonata: II. Allegro", false),
            ("Song (Part 1)", "Song (Part 2)", false),
            ("Song (Part 1)", "Song", true),
            ("Song (2009 Remaster)", "Song - Remastered", true),
            ("Freddie Freeloader", "Freddy Freeloader", true),
            ("All Blues", "Blue in Green", false),
            ("Creep", "Creep (Acoustic)", false),
        ] {
            assert_eq!(is_similar(a, b), similar, "{a} / {b}");
        }
    }
}
