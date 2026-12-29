//! Chooses among pressings of the same album.

use super::AlbumGroup;
use crate::catalog::CatalogRelease;
use crate::catalog::text::{normalize, similarity};

/// How alike the titles of a track must be on two pressings.
const SAME_TITLE: f32 = 0.8;

/// Whether two releases are the same album with the same tracks, so that only
/// details such as the country or the label differ.
pub(super) fn is_same_album(a: &CatalogRelease, b: &CatalogRelease) -> bool {
    let is_same_group = match (a.release_group.mbid, b.release_group.mbid) {
        (Some(a), Some(b)) => a == b,
        _ => normalize(&a.title) == normalize(&b.title),
    };
    let is_same_artist = match (a.artist.mbid, b.artist.mbid) {
        (Some(a), Some(b)) => a == b,
        _ => normalize(&a.artist.name) == normalize(&b.artist.name),
    };
    let mut pairs = a.tracks.iter().zip(&b.tracks);
    is_same_group
        && is_same_artist
        && a.tracks.len() == b.tracks.len()
        && pairs.all(|(a, b)| {
            (a.disc_number, a.position) == (b.disc_number, b.position)
                && similarity(&a.title, &b.title) >= SAME_TITLE
        })
}

/// Index of the pressing to use: the one whose barcode or date the files name,
/// else the earliest. The first one wins among equals.
pub(super) fn choose(group: &AlbumGroup, pressings: &[&CatalogRelease]) -> Option<usize> {
    let rank = |release: &CatalogRelease| {
        let mut tags = group.tracks.iter().map(|file| &file.tags);
        let has_barcode =
            release.barcode.is_some() && tags.clone().any(|tags| tags.barcode == release.barcode);
        let date = release.release_date.clone();
        let has_date = date.as_ref().is_some_and(|date| {
            tags.any(|tags| tags.date.as_ref().is_some_and(|tag| agree(tag, date)))
        });
        // Releases without a date come last.
        (!has_barcode, !has_date, date.is_none(), date)
    };
    (0..pressings.len()).min_by_key(|index| rank(pressings[*index]))
}

/// Whether two dates are the same as far as both are known.
fn agree(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}
