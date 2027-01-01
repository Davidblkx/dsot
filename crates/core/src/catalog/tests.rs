use serde_json::{Value, json};
use uuid::Uuid;

use super::*;
use crate::catalog::save_catalog_release;
use crate::model::{
    Artist, EntityKind, ExternalId, Recording, Release, ReleaseGroup, ReleaseGroupType, Track,
};
use crate::storage::DsotStore;
use crate::sync::NodeId;

const RELEASE: &str = "591f767a-b046-3671-afc7-aaea3804dc49";

fn uuid(digit: u8, kind: u8) -> String {
    format!("{digit}{kind}111111-1111-4111-8111-111111111111")
}

fn credit(name: &str, digit: u8) -> Value {
    let artist =
        json!({ "id": uuid(digit, 1), "name": name, "sort-name": name, "disambiguation": "" });
    json!([{ "name": name, "joinphrase": "", "artist": artist }])
}

fn fixture() -> mb::Release {
    let track = |n: u8, title: &str, by: Value| {
        json!({ "id": uuid(n, 2), "title": title, "position": n, "length": 1000,
            "recording": { "id": uuid(n, 3), "title": title, "length": 2000,
                           "isrcs": ["USSUB0200001"], "artist-credit": by } })
    };
    let source = json!({
        "id": RELEASE, "title": "Hits", "date": "2002-09-24", "barcode": "",
        "status": "Official", "country": "US", "artist-credit": credit("Various Artists", 9),
        "label-info": [{ "catalog-number": "X", "label": null },
                       { "label": { "id": "l", "name": "Kranky" } }],
        "release-group": { "id": uuid(9, 4), "title": "Hits", "primary-type": "Album",
                           "secondary-types": ["Live", "Compilation"],
                           "first-release-date": "1999-05" },
        "media": [
            { "position": 1, "format": "CD", "track-count": 1,
              "tracks": [track(1, "Canada", credit("Low", 1))] },
            { "position": 2, "format": "CD", "track-count": 2,
              "tracks": [track(2, "Time", credit("Pink Floyd", 2)), { "id": uuid(3, 2) }] }
        ]
    });
    serde_json::from_value(source).unwrap()
}

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

#[test]
fn responses_become_neutral_releases() {
    let hit = summary(fixture());
    assert_eq!(hit.track_count, Some(3));
    assert_eq!(hit.artist.as_deref(), Some("Various Artists"));
    let known = [&hit.country, &hit.format, &hit.label].map(Option::as_deref);
    assert_eq!(known, [Some("US"), Some("CD"), Some("Kranky")]);

    let release = convert(fixture()).unwrap();
    assert_eq!(release.external_id, RELEASE);
    assert_eq!(release.artist.name, "Various Artists");
    assert_eq!(
        (&release.barcode, &release.artist.disambiguation),
        (&None, &None)
    );
    assert_eq!(release.label.as_deref(), Some("Kranky"));
    assert_eq!(release.format.as_deref(), Some("CD"));
    assert_eq!(
        release.release_group.primary_type,
        Some(ReleaseGroupType::Compilation)
    );
    assert_eq!(release.release_group.first_release_year, Some(1999));
    assert_eq!(release.country.as_deref(), Some("US"));
    let places: Vec<_> = release
        .tracks
        .iter()
        .map(|t| (t.disc_number, t.position, t.title.as_str()))
        .collect();
    assert_eq!(places, [(1, 1, "Canada"), (2, 2, "Time")]);
    let recording = &release.tracks[1].recording;
    assert_eq!(recording.artist.as_ref().unwrap().name, "Pink Floyd");
    assert_eq!(recording.duration_ms, Some(2000));

    let mut broken = fixture();
    broken.release_group = None;
    assert!(matches!(
        convert(broken),
        Err(DsotError::MusicBrainzIncomplete(_))
    ));
}

#[test]
fn saving_a_release_twice_changes_nothing() {
    let mut store = store();
    let release = convert(fixture()).unwrap();
    let saved = save_catalog_release(&mut store.library(), MUSICBRAINZ, &release).unwrap();
    let root = store.root_hash().unwrap();
    let again = save_catalog_release(&mut store.library(), MUSICBRAINZ, &release).unwrap();
    assert_eq!((again, store.root_hash().unwrap()), (saved.clone(), root));

    let library = store.library();
    assert_eq!(library.list::<Artist>().unwrap().len(), 3);
    assert_eq!(library.list::<Track>().unwrap().len(), 2);
    let by = library.artists_named("Low").unwrap().remove(0);
    assert_eq!(saved.tracks[0].1.artist_id, Some(by.id));
    assert_eq!(saved.release.release_date.as_deref(), Some("2002-09-24"));
    assert_eq!(saved.release.country.as_deref(), Some("US"));
    assert_eq!(saved.release_group.first_release_year, Some(1999));
}

#[test]
fn entries_made_from_tags_are_completed() {
    let mut store = store();
    let mut library = store.library();
    let artist = Artist::new("various artists");
    let group = ReleaseGroup::new(artist.id, "HITS");
    let release = Release {
        label: Some("My label".into()),
        ..Release::new(group.id, "Hits")
    };
    let recording = Recording::new("CANADA");
    let track = Track::new(release.id, recording.id, 1, "CANADA");
    library.put(&artist).unwrap();
    library.put(&group).unwrap();
    library.put(&release).unwrap();
    library.put(&recording).unwrap();
    library.put(&track).unwrap();

    let source = convert(fixture()).unwrap();
    let saved = save_catalog_release(&mut library, MUSICBRAINZ, &source).unwrap();
    assert_eq!(
        (saved.artist.id, saved.release_group.id, saved.release.id),
        (artist.id, group.id, release.id)
    );
    assert_eq!(saved.release.mbid, source.mbid);
    assert_eq!(saved.release.label.as_deref(), Some("My label"), "kept");
    let (first, first_recording) = &saved.tracks[0];
    assert_eq!((first.id, first_recording.id), (track.id, recording.id));
    assert_eq!(first.title, "CANADA");
    assert_eq!(first_recording.mbid, source.tracks[0].recording.mbid);
    assert_eq!(library.list::<Track>().unwrap().len(), 2);

    // The same without any identifiers, as other catalogs may have none.
    let mut bare = source;
    bare.mbid = None;
    bare.artist.mbid = None;
    bare.artist.external_id = None;
    bare.release_group.mbid = None;
    bare.release_group.external_id = None;
    for track in &mut bare.tracks {
        track.mbid = None;
        track.external_id = None;
        track.recording.mbid = None;
        track.recording.external_id = None;
        track.recording.isrc = None;
    }
    let again = save_catalog_release(&mut library, MUSICBRAINZ, &bare).unwrap();
    assert_eq!(again, saved);
}

#[test]
fn searches_tolerate_punctuation() {
    let query = |album: &str, artist: Option<&str>| {
        lucene_query(&CatalogSearchQuery {
            album: album.into(),
            artist: artist.map(Into::into),
            limit: 5,
        })
    };
    assert_eq!(
        query("The Wall (Deluxe) [CD1]", Some("AC/DC")),
        "release:(the wall deluxe cd1) AND artist:(ac dc)"
    );
    assert_eq!(query("( ) \"\\", None), "release:\"( ) \"");
}

/// A release of a catalog without MBIDs.
fn foreign(id: &str) -> CatalogRelease {
    let artist = |id: &str, name: &str| CatalogArtist {
        external_id: Some(id.into()),
        name: name.into(),
        ..Default::default()
    };
    let tracks = [("71", "Canada"), ("72", "Time")].into_iter().zip(1..);
    let tracks = tracks.map(|((id, title), position)| CatalogTrack {
        external_id: Some(id.into()),
        disc_number: 1,
        position,
        title: title.into(),
        recording: CatalogRecording {
            external_id: Some(id.into()),
            title: title.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    CatalogRelease {
        external_id: id.into(),
        title: "Trust".into(),
        artist: artist("27", "Low"),
        release_group: CatalogReleaseGroup {
            title: "Trust".into(),
            ..Default::default()
        },
        barcode: Some("724384960650".into()),
        tracks: tracks.collect(),
        ..Default::default()
    }
}

#[test]
fn ids_of_any_provider_prevent_duplicates() {
    let mut store = store();
    let mut source = foreign("302127");
    let saved = save_catalog_release(&mut store.library(), "Deezer", &source).unwrap();
    let root = store.root_hash().unwrap();
    let again = save_catalog_release(&mut store.library(), "deezer", &source).unwrap();
    assert_eq!((again, store.root_hash().unwrap()), (saved.clone(), root));
    let mut library = store.library();
    let ids: Vec<ExternalId> = library.list().unwrap();
    assert_eq!(ids.len(), 6, "artist, release, two tracks and recordings");
    assert!(ids.iter().all(|id| id.provider == "deezer"));

    // Still the same after everything was renamed there.
    source.title = "Trust (Deluxe)".into();
    source.artist.name = "LOW (band)".into();
    for track in &mut source.tracks {
        track.title += " (Live)";
        track.recording.title += " (Live)";
    }
    let renamed = save_catalog_release(&mut library, "deezer", &source).unwrap();
    assert_eq!(renamed.release, saved.release);
    assert_eq!(renamed.tracks, saved.tracks);
    assert_eq!(library.list::<Artist>().unwrap().len(), 1);
    assert_eq!(library.list::<Recording>().unwrap().len(), 2);
}

#[test]
fn editions_of_other_catalogs_are_kept_apart() {
    let mut store = store();
    let mut library = store.library();
    let digital = save_catalog_release(&mut library, "deezer", &foreign("302127")).unwrap();
    let mut source = foreign("9");
    source.artist.external_id = Some("55".into());
    let same = save_catalog_release(&mut library, "discogs", &source).unwrap();
    assert_eq!(same.release.id, digital.release.id, "same barcode");
    let kind = EntityKind::Release;
    let ids = library.external_ids_of(&kind, digital.release.id).unwrap();
    let ids: Vec<_> = ids.iter().map(|id| id.provider.as_str()).collect();
    assert_eq!(ids, ["deezer", "discogs"]);

    for (id, barcode) in [("10", None), ("11", Some("999".to_string()))] {
        source.external_id = id.into();
        source.barcode = barcode;
        let vinyl = save_catalog_release(&mut library, "discogs", &source).unwrap();
        assert_ne!(vinyl.release.id, digital.release.id);
        assert_eq!(vinyl.release_group.id, digital.release_group.id);
    }

    // Another artist of the same name, as far as the catalog knows.
    let mut other = foreign("12");
    other.artist.external_id = Some("28".into());
    let other = save_catalog_release(&mut library, "deezer", &other).unwrap();
    assert_ne!(other.artist.id, digital.artist.id);
}
