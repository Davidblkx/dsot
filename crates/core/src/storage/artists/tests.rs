use uuid::Uuid;

use super::*;
use crate::DsotError;
use crate::model::{
    ArtistAlias, EntityId, EntityKind, ExternalId, Recording, Release, ReleaseGroup,
    ReleaseGroupContributor,
};
use crate::storage::DsotStore;
use crate::sync::NodeId;

const MBID: &str = "83d91898-7763-47d7-b03b-b92132375c47";
const OTHER_MBID: &str = "66c662b6-6e2f-4930-8610-912e24c63ed1";

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

fn add(library: &mut LibraryService<'_>, name: &str, releases: usize) -> Artist {
    let artist = Artist::new(name);
    library.put(&artist).unwrap();
    for number in 0..releases {
        let group = ReleaseGroup::new(artist.id, format!("{name} {number}"));
        library.put(&group).unwrap();
        library.put(&Release::new(group.id, "Release")).unwrap();
    }
    artist
}

fn merge(
    library: &mut LibraryService<'_>,
    target: &Artist,
    sources: &[EntityId],
) -> Result<MergeArtistsReport> {
    library.merge_artists(&MergeArtistsRequest {
        target_id: target.id,
        source_ids: sources.to_vec(),
    })
}

fn alias_names(library: &LibraryService<'_>, artist: &Artist) -> Vec<String> {
    let aliases = library.aliases_of(artist.id).unwrap().into_iter();
    aliases.map(|alias| alias.name).collect()
}

#[test]
fn artists_are_listed_with_their_releases() {
    let mut store = store();
    let mut library = store.library();
    let low = add(&mut library, "Low", 3);
    let gone = add(&mut library, "Gone", 1);
    add(&mut library, "Björk", 0);
    let groups = library.release_groups_of(low.id).unwrap();
    library.delete::<ReleaseGroup>(groups[0].id).unwrap();
    let release = library.releases_of(groups[1].id).unwrap().remove(0);
    library.put(&Release::new(groups[2].id, "Deluxe")).unwrap();
    library.delete::<Release>(release.id).unwrap();
    library.delete::<Artist>(gone.id).unwrap();

    let summaries = library.list_artist_summaries().unwrap();
    let counts: Vec<_> = summaries
        .iter()
        .map(|s| (s.artist.name.as_str(), s.release_count))
        .collect();
    assert_eq!(counts, [("Björk", 0), ("Low", 2)]);
    let json = serde_json::to_value(&summaries[1]).unwrap();
    assert_eq!(
        (&json["name"], &json["release_count"]),
        (&"Low".into(), &2.into())
    );
}

#[test]
fn artists_that_may_be_the_same_are_grouped() {
    let mut store = store();
    let mut library = store.library();
    add(&mut library, "ACDC", 0);
    add(&mut library, "AC/DC", 2);
    add(&mut library, "The Beatles", 1);
    add(&mut library, "Beatles", 1);
    add(&mut library, "Simon & Garfunkel", 0);
    add(&mut library, "Simon and Garfunkel", 0);
    let deleted = add(&mut library, "low", 0);
    add(&mut library, "Low", 0);
    library.delete::<Artist>(deleted.id).unwrap();
    // By alias and by MBID, one after the other.
    let prince = add(&mut library, "Prince", 0);
    let mut symbol = add(&mut library, "O(+>", 0);
    let mut formerly = add(&mut library, "The Artist", 3);
    library
        .put(&ArtistAlias::new(prince.id, "The O(+>"))
        .unwrap();
    for artist in [&mut symbol, &mut formerly] {
        artist.mbid = Some(MBID.parse().unwrap());
        library.put(artist).unwrap();
    }

    let groups = library.duplicate_artist_groups().unwrap();
    let names: Vec<(&str, Vec<&str>)> = groups
        .iter()
        .map(|group| {
            let names = group.artists.iter().map(|a| a.artist.name.as_str());
            (group.key.as_str(), names.collect())
        })
        .collect();
    let expected = [
        ("acdc", vec!["AC/DC", "ACDC"]),
        ("artist", vec!["The Artist", "Prince", "O(+>"]),
        ("beatles", vec!["The Beatles", "Beatles"]),
        (
            "simonandgarfunkel",
            vec!["Simon & Garfunkel", "Simon and Garfunkel"],
        ),
    ];
    // "O(+>" has a single letter, so its alias does not count.
    let mut expected = expected.to_vec();
    expected[1].1.remove(1);
    assert_eq!(names, expected);
}

#[test]
fn an_alias_leads_to_the_artist_of_that_name() {
    let mut store = store();
    let mut library = store.library();
    let sean = add(&mut library, "Diddy", 1);
    add(&mut library, "Puff Daddy", 0);
    library
        .put(&ArtistAlias::new(sean.id, "puff daddy"))
        .unwrap();
    let groups = library.duplicate_artist_groups().unwrap();
    assert_eq!((groups.len(), groups[0].artists.len()), (1, 2));
    assert_eq!(groups[0].artists[0].artist.id, sean.id);
}

#[test]
fn merging_keeps_everything() {
    let mut store = store();
    let mut library = store.library();
    let target = Artist {
        mbid: Some(MBID.parse().unwrap()),
        ..add(&mut library, "AC/DC", 1)
    };
    library.put(&target).unwrap();
    let first = Artist {
        mbid: Some(OTHER_MBID.parse().unwrap()),
        disambiguation: Some("Australian".into()),
        ..add(&mut library, "ACDC", 2)
    };
    library.put(&first).unwrap();
    let second = Artist {
        sort_name: Some("AC DC".into()),
        disambiguation: Some("ignored".into()),
        ..add(&mut library, "ac/dc", 0)
    };
    library.put(&second).unwrap();
    for (artist, name) in [
        (&target, "Acca Dacca"),
        (&first, "ACCA DACCA"),
        (&first, "AC-DC"),
    ] {
        library.put(&ArtistAlias::new(artist.id, name)).unwrap();
    }
    let recording = Recording {
        artist_id: Some(second.id),
        ..Recording::new("Thunderstruck")
    };
    library.put(&recording).unwrap();
    for (artist, id) in [(&target, "1"), (&first, "1"), (&first, "2")] {
        let kind = EntityKind::Artist;
        library
            .register_external_id(kind, artist.id, "deezer", id)
            .unwrap();
    }

    let report = merge(&mut library, &target, &[first.id, second.id, first.id]).unwrap();
    assert_eq!(report.target.sort_name.as_deref(), Some("AC DC"));
    assert_eq!(report.target.disambiguation.as_deref(), Some("Australian"));
    assert_eq!(report.target.mbid, target.mbid);
    assert_eq!((report.merged_count, report.aliases_added), (2, 2));
    assert_eq!(
        (report.release_groups_moved, report.recordings_moved),
        (2, 1)
    );
    assert_eq!(
        report.external_ids_moved, 2,
        "a Deezer id and the other MBID"
    );

    let artists = library.list_artist_summaries().unwrap();
    assert_eq!(artists.len(), 1);
    assert_eq!(
        (&artists[0].artist, artists[0].release_count),
        (&report.target, 3)
    );
    assert_eq!(
        alias_names(&library, &target),
        ["AC-DC", "Acca Dacca", "ACDC"]
    );
    assert_eq!(
        library.list::<ArtistAlias>().unwrap().len(),
        3,
        "none is left behind"
    );
    let recording: Recording = library.require(recording.id).unwrap();
    assert_eq!(recording.artist_id, Some(target.id));
    assert_eq!(library.list::<ExternalId>().unwrap().len(), 3);
    let by_mbid = library.find_by_external_id::<Artist>("musicbrainz", OTHER_MBID);
    assert_eq!(by_mbid.unwrap().unwrap().id, target.id);
}

#[test]
fn merged_artists_contribute_to_an_album_once() {
    let mut store = store();
    let mut library = store.library();
    let target = add(&mut library, "AC/DC", 1);
    let first = add(&mut library, "ACDC", 1);
    let second = add(&mut library, "ac dc", 0);
    let other = add(&mut library, "Other", 3);
    let groups = library.release_groups_of(other.id).unwrap();
    let own = library.release_groups_of(target.id).unwrap().remove(0);
    let theirs = library.release_groups_of(first.id).unwrap().remove(0);
    for (group, artist) in [
        (&groups[0], &target),
        (&groups[0], &first),
        (&groups[1], &first),
        (&groups[1], &second),
        // None of these makes sense once they are the same artist.
        (&own, &first),
        (&theirs, &target),
        (&theirs, &second),
    ] {
        let link = ReleaseGroupContributor::new(group.id, artist.id);
        library.put(&link).unwrap();
    }
    let report = merge(&mut library, &target, &[first.id, second.id]).unwrap();
    assert_eq!(report.contributions_moved, 1);
    let links: Vec<ReleaseGroupContributor> = library.list().unwrap();
    assert!(links.iter().all(|link| link.artist_id == target.id));
    let mut albums: Vec<_> = links.iter().map(|link| link.release_group_id).collect();
    albums.sort();
    let mut expected = vec![groups[0].id, groups[1].id];
    expected.sort();
    assert_eq!(albums, expected);
}

#[test]
fn merges_that_make_no_sense_change_nothing() {
    let mut store = store();
    let (low, gone) = {
        let mut library = store.library();
        let artists = (add(&mut library, "Low", 1), add(&mut library, "Gone", 0));
        library.delete::<Artist>(artists.1.id).unwrap();
        artists
    };
    let before = store.root_hash().unwrap();
    let mut library = store.library();
    let other = Artist::new("Never saved");
    for sources in [vec![], vec![low.id]] {
        let error = merge(&mut library, &low, &sources).unwrap_err();
        assert!(matches!(error, DsotError::InvalidInput(_)));
    }
    for (target, source) in [(&low, &gone), (&low, &other), (&gone, &low)] {
        let error = merge(&mut library, target, &[source.id]).unwrap_err();
        assert!(matches!(error, DsotError::NotFound { .. }));
    }
    assert_eq!(store.root_hash().unwrap(), before);
}

#[test]
fn names_of_merged_artists_still_lead_to_the_other_one() {
    let mut store = store();
    let mut library = store.library();
    let target = add(&mut library, "AC/DC", 1);
    let source = add(&mut library, "ACDC", 1);
    merge(&mut library, &target, &[source.id]).unwrap();
    assert_eq!(
        library.artists_named("acdc").unwrap(),
        std::slice::from_ref(&target)
    );
    assert!(library.is_artist_called(&target, "acdc").unwrap());
    // Not if it could be several, or if somebody has that name.
    let other = add(&mut library, "Tribute", 0);
    library.put(&ArtistAlias::new(other.id, "ACDC")).unwrap();
    assert!(library.artists_named("ACDC").unwrap().is_empty());
    let named = add(&mut library, "ACDC", 0);
    assert_eq!(library.artists_named("ACDC").unwrap(), [named]);
}
