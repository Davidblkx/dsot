//! Curates artists and watches tasks like an app does.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of dsot-core")]
#[path = "../../core/tests/common/http.rs"]
mod mock_http;

use std::sync::Arc;

use dsot_ffi::{DsotApp, EnrichArtistRequest, FfiError, TaskKind, TaskStatus};
use mock_http::{MockHttp, Response};
use serde_json::json;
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

#[test]
fn artists_are_merged_and_completed() {
    let server = MockHttp::start(|request, _| {
        let artist = json!({ "id": 115, "name": "AC/DC" });
        Response::json(&match request.target.as_str() {
            "/artist/115" => artist,
            _ => json!({ "data": [artist] }),
        })
    });
    let (_dir, app) = open(&server.url);
    let artist = |name: &str| app.create_artist(name.into(), None, None).unwrap().id;
    let (target, source) = (artist("ACDC"), artist("The ACDC"));
    let artists = app.list_artists().unwrap();
    assert_eq!((artists.len(), artists[0].release_count), (2, 0));
    let groups = app.duplicate_artist_groups().unwrap();
    assert_eq!(
        (groups[0].key.as_str(), groups[0].artists.len()),
        ("acdc", 2)
    );
    let merged = app.merge_artists(target.clone(), vec![target.clone()]);
    assert!(matches!(merged, Err(FfiError::InvalidInput { .. })));
    let report = app.merge_artists(target.clone(), vec![source]).unwrap();
    assert_eq!((report.merged_count, report.aliases_added), (1, 1));

    let found = app
        .search_catalog_artists("acdc".into(), None, None)
        .unwrap();
    assert_eq!((found.results.len(), found.problems.len()), (1, 0));
    let hit = found.results[0].clone();
    let details = app.lookup_catalog_artist(hit.provider, hit.external_id);
    let details = details.unwrap();
    assert_eq!((details.name.as_str(), details.mbid), ("AC/DC", None));
    let request = EnrichArtistRequest {
        name: Some(details.name),
        mbid: Some("66c662b6-6e2f-4930-8610-912e24c63ed1".into()),
        provider: Some(details.provider),
        external_id: Some(details.external_id),
        ..Default::default()
    };
    let report = app.enrich_artist(target.clone(), request).unwrap();
    assert_eq!(report.artist.name, "AC/DC");
    assert!(report.external_id_added && report.artist.mbid.is_some());
    let request = EnrichArtistRequest {
        mbid: Some("bogus".into()),
        ..Default::default()
    };
    let invalid = app.enrich_artist(target, request).unwrap_err();
    assert!(
        matches!(invalid, FfiError::InvalidInput { .. }),
        "{invalid}"
    );
}

#[test]
fn tasks_are_listed_and_cleared() {
    let (_dir, app) = open("http://127.0.0.1:9");
    let report = app.storage_scan(Vec::new(), false).unwrap();
    assert!(!report.stopped);
    let tasks = app.tasks();
    assert_eq!(
        (tasks[0].kind, tasks[0].status),
        (TaskKind::Scan, TaskStatus::Completed)
    );
    assert!(!app.cancel_task(tasks[0].id));
    assert_eq!(app.clear_finished_tasks(), 1);
    assert!(app.tasks().is_empty());
}
