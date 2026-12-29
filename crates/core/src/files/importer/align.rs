//! Pairs files with the tracks of a release.

use std::collections::HashSet;

use super::ProbedFile;
use crate::catalog::text::normalize;
use crate::catalog::{CatalogRelease, CatalogTrack};

/// For every file, the index of its track in `release.tracks`, if there is
/// one. No track is used twice.
///
/// Track numbers decide if they are complete, then titles. Otherwise files are
/// taken to be in the right order if there are as many as tracks.
pub(super) fn align(files: &[ProbedFile], release: &CatalogRelease) -> Vec<Option<usize>> {
    let tracks = &release.tracks;
    let by_number = pair(files, tracks, |file, track| {
        let place = (file.tags.disc.unwrap_or(1), file.tags.track);
        place == (track.disc_number, Some(track.position))
    });
    if by_number.iter().all(Option::is_some) {
        return by_number;
    }
    let by_title = pair(files, tracks, |file, track| {
        let title = file.tags.title.as_deref().map(normalize);
        title.is_some_and(|title| title == normalize(&track.title))
    });
    if by_title.iter().all(Option::is_some) {
        return by_title;
    }
    if files.len() == tracks.len() {
        let mut order: Vec<_> = (0..tracks.len()).collect();
        order.sort_by_key(|index| (tracks[*index].disc_number, tracks[*index].position));
        return order.into_iter().map(Some).collect();
    }
    // Titles say more than numbers where the two disagree.
    let mut used: HashSet<_> = by_title.iter().copied().flatten().collect();
    let pairs = by_title.into_iter().zip(by_number);
    pairs
        .map(|(title, number)| title.or_else(|| number.filter(|index| used.insert(*index))))
        .collect()
}

fn pair(
    files: &[ProbedFile],
    tracks: &[CatalogTrack],
    fits: impl Fn(&ProbedFile, &CatalogTrack) -> bool,
) -> Vec<Option<usize>> {
    let mut used = HashSet::new();
    let mut find = |file| {
        let mut fitting = (0..tracks.len()).filter(|index| fits(file, &tracks[*index]));
        fitting.find(|index| used.insert(*index))
    };
    files.iter().map(&mut find).collect()
}
