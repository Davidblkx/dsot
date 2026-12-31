//! Finds artists that may be the same.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use super::ArtistSummary;
use crate::catalog::text::normalize;
use crate::error::Result;
use crate::model::ArtistAlias;
use crate::storage::LibraryService;

/// Shorter names say too little.
const MIN_KEY_CHARS: usize = 2;

/// Artists that may be the same one, the most likely primary one first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DuplicateArtistGroup {
    /// The name that they share, in its simplest form.
    pub key: String,
    pub artists: Vec<ArtistSummary>,
}

/// The simplest form of a name: "The AC/DC" and "ACDC" are both `acdc`.
fn name_key(name: &str) -> Option<String> {
    let name = normalize(name);
    let name = name.strip_prefix("the ").unwrap_or(&name);
    let mut key: String = name.chars().filter(|c| c.is_alphanumeric()).collect();
    if key.is_empty() {
        key = name.split_whitespace().collect(); // such as "!!!"
    }
    (key.chars().count() >= MIN_KEY_CHARS).then_some(key)
}

/// Sets of indexes that grow together.
struct Groups(Vec<usize>);

impl Groups {
    fn root(&mut self, mut index: usize) -> usize {
        while self.0[index] != index {
            self.0[index] = self.0[self.0[index]];
            index = self.0[index];
        }
        index
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }
}

impl LibraryService<'_> {
    /// Artists with nearly the same name, the same MBID, or a name that is an
    /// alias of another one.
    pub fn duplicate_artist_groups(&self) -> Result<Vec<DuplicateArtistGroup>> {
        let artists = self.list_artist_summaries()?;
        let mut groups = Groups((0..artists.len()).collect());
        let (mut names, mut mbids, mut ids) = (HashMap::new(), HashMap::new(), HashMap::new());
        for (index, ArtistSummary { artist, .. }) in artists.iter().enumerate() {
            ids.insert(artist.id, index);
            if let Some(key) = name_key(&artist.name) {
                groups.join(*names.entry(key).or_insert(index), index);
            }
            if let Some(mbid) = artist.mbid {
                groups.join(*mbids.entry(mbid).or_insert(index), index);
            }
        }
        for alias in self.list::<ArtistAlias>()? {
            let named = name_key(&alias.name).and_then(|key| names.get(&key));
            if let (Some(named), Some(owner)) = (named, ids.get(&alias.artist_id)) {
                groups.join(*named, *owner);
            }
        }

        let mut members: BTreeMap<usize, Vec<ArtistSummary>> = BTreeMap::new();
        for (index, artist) in artists.into_iter().enumerate() {
            members.entry(groups.root(index)).or_default().push(artist);
        }
        let duplicates = members.into_values().filter(|artists| artists.len() > 1);
        let mut duplicates: Vec<_> = duplicates.map(describe).collect();
        duplicates.sort_by_key(|group| (group.key.clone(), group.artists[0].artist.id));
        Ok(duplicates)
    }
}

fn describe(mut artists: Vec<ArtistSummary>) -> DuplicateArtistGroup {
    artists.sort_by_key(|summary| (Reverse(summary.release_count), summary.artist.id));
    let first = &artists[0].artist.name;
    DuplicateArtistGroup {
        key: name_key(first).unwrap_or_else(|| first.clone()),
        artists,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_reduced_to_what_matters() {
        for (name, key) in [
            ("AC/DC", "acdc"),
            ("The Beatles", "beatles"),
            ("Simon & Garfunkel", "simonandgarfunkel"),
            ("Sigur Rós", "sigurros"),
            ("Guns N’ Roses", "gunsnroses"),
            ("東京事変", "東京事変"),
            ("Theory", "theory"),
            ("!!!", "!!!"),
        ] {
            assert_eq!(name_key(name).as_deref(), Some(key));
        }
        for name in ["", " ", "X", "The X"] {
            assert_eq!(name_key(name), None, "{name}");
        }
    }
}
