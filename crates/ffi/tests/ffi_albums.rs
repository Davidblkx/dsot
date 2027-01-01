//! Albums, composers and virtual editions like an app uses them.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of dsot-core")]
#[path = "../../core/tests/common/http.rs"]
mod mock_http;

use std::sync::Arc;

use dsot_ffi::{DsotApp, FfiError, MatchConfidence, ReleaseGroupPatch, VirtualTrackInput};
use mock_http::{MockHttp, Response};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Only asks the given Deezer.
fn open(deezer: &str) -> (TempDir, Arc<DsotApp>) {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).display().to_string();
    std::fs::create_dir(path("music")).unwrap();
    let text = format!(
        "[network]\nenabled = false\n[storage.local.default]\npath = '{}'\n\
         [catalog]\nproviders = [\"deezer\"]\n[catalog.deezer]\nbase_url = \"{deezer}\"\n",
        path("music")
    );
    std::fs::write(path("config.toml"), text).unwrap();
    let app = DsotApp::open(path("data"), Some(path("config.toml")), None);
    (dir, app.unwrap())
}

/// A deluxe edition with the id 1, and the original with the id 2.
fn deezer() -> MockHttp {
    let album = |id: u32| {
        let artist = json!({ "id": 7, "name": "Miles Davis" });
        let titles: &[&str] = match id {
            1 => &["So What", "So What (live)", "Blue in Green"],
            _ => &["So What", "Blue in Green", "All Blues"],
        };
        let tracks = titles.iter().zip(1..).map(|(title, position)| {
            json!({ "id": id * 10 + position, "title": title, "duration": 60,
                "disk_number": 1, "track_position": position, "artist": artist })
        });
        let tracks: Vec<Value> = tracks.collect();
        let (title, date) = match id {
            1 => ("Kind of Blue (Deluxe)", "2009-01-20"),
            _ => ("Kind of Blue", "1959-08-17"),
        };
        json!({ "id": id, "title": title, "release_date": date, "record_type": "album",
            "nb_tracks": 3, "artist": artist, "tracks": { "data": tracks } })
    };
    MockHttp::start(move |request, _| {
        Response::json(&match request.target.as_str() {
            "/album/1" => album(1),
            "/album/2" => album(2),
            _ => json!({ "data": [album(1), album(2)] }),
        })
    })
}

#[test]
fn an_edition_is_chosen_mapped_and_created() {
    let server = deezer();
    let (_dir, app) = open(&server.url);
    let source = app.catalog_import("deezer:1".into()).unwrap().release;
    let report = app.edition_candidates(source.id.clone()).unwrap();
    let found = report.candidates.iter();
    let found: Vec<_> = found
        .map(|x| (x.external_id.as_str(), x.in_library))
        .collect();
    assert_eq!(found, [("2", false), ("1", true)]);

    let preview = app.preview_virtual_edition(source.id.clone(), "deezer".into(), "2".into());
    let preview = preview.unwrap();
    let confidence: Vec<_> = preview.matches.iter().map(|x| x.confidence).collect();
    let expected = [
        MatchConfidence::Exact,
        MatchConfidence::Exact,
        MatchConfidence::Unmatched,
    ];
    assert_eq!(confidence, expected);
    let live = &preview.source_tracks[1];
    // The user prefers something else for the last one.
    let tracks = preview.matches.iter().map(|found| VirtualTrackInput {
        disc_number: found.disc_number,
        position: found.position,
        title: found.title.clone(),
        recording_id: found
            .suggested_recording_id
            .clone()
            .or(Some(live.recording_id.clone())),
        duration_ms: found.duration_ms,
    });
    let tracks: Vec<_> = tracks.collect();
    let edition = preview.edition;
    let created = app.create_virtual_edition(source.id.clone(), edition.clone(), tracks, true);
    let created = created.unwrap();
    assert_eq!(
        created.release.derived_from_release_id,
        Some(source.id.clone())
    );
    assert_eq!(created.derived_from, Some(source.clone()));
    assert_eq!(created.tracks[2].recording_id, live.recording_id);
    assert_eq!(created.editions.len(), 2);
    let album = created.release_group.unwrap();
    assert_eq!(album.default_release_id, Some(created.release.id.clone()));
    let again = app.create_virtual_edition(source.id, edition, Vec::new(), false);
    assert!(matches!(again, Err(FfiError::InvalidInput { .. })));
    let listed = app.list_albums().unwrap().remove(0);
    assert_eq!(listed.effective_release_id, Some(created.release.id));
    assert_eq!(
        (listed.release_count, listed.effective_year),
        (2, Some(1959))
    );
}

#[test]
fn albums_and_composers_are_edited() {
    let server = deezer();
    let (_dir, app) = open(&server.url);
    let imported = app.catalog_import("deezer:2".into()).unwrap();
    let album = imported.release.release_group_id.clone();
    let patch = ReleaseGroupPatch {
        primary_type: Some("live".into()),
        first_release_year: Some(1960),
        default_release_id: Some(imported.release.id.clone()),
        ..Default::default()
    };
    let changed = app.update_release_group(album.clone(), patch).unwrap();
    assert_eq!(changed.first_release_year, Some(1960));
    let clear = ReleaseGroupPatch {
        clear_first_release_year: true,
        clear_default_release: true,
        ..Default::default()
    };
    let cleared = app.update_release_group(album.clone(), clear).unwrap();
    let values = (cleared.first_release_year, cleared.default_release_id);
    assert_eq!(values, (None, None));
    let details = app.get_artist(imported.artist.id).unwrap();
    assert_eq!(details.discography.live_albums[0].id, album);

    let guest = app.create_artist("Coltrane".into(), None, None).unwrap();
    let added = app.add_album_contributor(album.clone(), guest.id.clone());
    assert_eq!(added.unwrap(), std::slice::from_ref(&guest));
    let details = app.get_artist(guest.id.clone()).unwrap();
    assert_eq!(details.discography.appears_on.len(), 1);
    let left = app.remove_album_contributor(album.clone(), guest.id);
    assert!(left.unwrap().is_empty());

    let composer = app.create_composer("Evans".into(), None, None).unwrap();
    let id = || composer.id.clone();
    let renamed = app.update_composer(id(), Some("Bill Evans".into()), None, None);
    let renamed = renamed.unwrap();
    let set = app.set_album_composers(album.clone(), vec![id()]);
    assert_eq!(set.unwrap(), std::slice::from_ref(&renamed));
    assert_eq!(app.search("bill".into()).unwrap().composers.len(), 1);
    assert_eq!(app.list_composers().unwrap()[0].album_count, 1);
    assert_eq!(app.get_composer(id()).unwrap().albums[0].id, album);
    let details = app.get_release_group(album).unwrap();
    assert_eq!(details.composers, [renamed]);
    app.delete_composer(id()).unwrap();
    assert!(app.list_composers().unwrap().is_empty());
}
