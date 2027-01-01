//! Discogs, played by a local server.

#![cfg(test)]

#[allow(dead_code, reason = "shared with other tests")]
#[cfg(test)]
#[path = "common/http.rs"]
mod http;

use dsot_core::DsotError;
use dsot_core::catalog::{
    CatalogProvider, CatalogSearchQuery, DiscogsCatalogProvider, RequestPolicy,
    save_catalog_release,
};
use dsot_core::config::{DiscogsConfig, Secret};
use dsot_core::model::{ReleaseGroup, Track};
use dsot_core::storage::DsotStore;
use dsot_core::sync::NodeId;
use http::{MockHttp, Response};
use serde_json::{Value, json};
use uuid::Uuid;

fn provider(server: &MockHttp, token: Option<&str>) -> DiscogsCatalogProvider {
    let config = DiscogsConfig {
        base_url: Some(server.url.clone()),
        token: token.map(Secret::new),
        ..Default::default()
    };
    DiscogsCatalogProvider::new(&config).with_policy(RequestPolicy::immediate())
}

fn query(artist: &str) -> CatalogSearchQuery {
    CatalogSearchQuery {
        album: "Trust & more".into(),
        artist: Some(artist.into()),
        limit: 5,
    }
}

fn release() -> Value {
    let track = |position: &str, title: &str, duration: &str| json!({ "position": position, "type_": "track", "title": title, "duration": duration });
    let heading =
        json!({ "position": "", "type_": "heading", "title": "Side One", "duration": "" });
    let medley = json!({ "position": "", "type_": "index", "title": "Suite", "duration": "9:00",
        "sub_tracks": [track("B1a", "First", ""), track("B1b", "Second", "")] });
    let work = json!({ "position": "", "type_": "index", "title": "Symphony", "duration": "",
        "sub_tracks": [track("C1", "Allegro", "1:02:03"), track("D1", "Largo", "")] });
    let mut guest = track("A2", "Canada", "3:45");
    guest["artists"] = json!([{ "id": 7, "name": "Someone (12)", "join": "" }]);
    json!({
        "id": 249504, "title": "Trust", "master_id": 4300, "year": 2002, "country": "US",
        "released": "2002-09-00", "artists": [{ "id": 66852, "name": "Low (2)", "join": "" }],
        "labels": [{ "name": "Kranky", "catno": "krank052" }, { "name": "Other" }],
        "formats": [{ "name": "Vinyl", "qty": "2", "descriptions": ["LP"] }],
        "identifiers": [{ "type": "Matrix / Runout", "value": "X" },
                        { "type": "Barcode", "value": "7 96441 80521 5" }],
        "tracklist": [heading, track("A1", "Amazing Grace", "4:59"), guest, medley, work]
    })
}

#[tokio::test]
async fn searches_are_authorized() {
    let server = MockHttp::start(|_, _| {
        let result = |id: u32, title: &str| {
            json!({ "id": id, "title": title, "year": "2002",
            "country": "Europe", "format": ["Vinyl", "LP"], "label": ["Kranky", "Other"] })
        };
        Response::json(&json!({ "pagination": {}, "results": [
            result(249504, "Low (2) - Trust - Live"), result(1, "Untitled") ] }))
    });
    let discogs = provider(&server, Some("s3cret"));
    assert!(discogs.is_configured());
    let found = discogs.search_releases(&query("Low")).await.unwrap();
    assert_eq!(found[0].external_id, "249504");
    assert_eq!(found[0].title, "Trust - Live");
    assert_eq!(found[0].artist.as_deref(), Some("Low"));
    assert_eq!(found[0].release_date.as_deref(), Some("2002"));
    let known = [&found[0].country, &found[0].format, &found[0].label].map(Option::as_deref);
    assert_eq!(known, [Some("Europe"), Some("Vinyl"), Some("Kranky")]);
    assert_eq!(
        (&found[1].artist, found[1].title.as_str()),
        (&None, "Untitled")
    );
    discogs
        .search_releases(&query("Various Artists"))
        .await
        .unwrap();
    let search = "/database/search?type=release&release_title=Trust & more&per_page=5";
    assert_eq!(
        server.targets(),
        [
            format!("{search}&artist=Low"),
            format!("{search}&artist=Various")
        ]
    );
    let headers = &server.requests()[0].headers;
    assert!(headers.contains(&"authorization: Discogs token=s3cret".to_string()));
    let agent = headers
        .iter()
        .find(|h| h.starts_with("user-agent: "))
        .unwrap();
    assert!(
        agent.contains("dsot/") && agent.contains("+https://"),
        "{agent}"
    );
}

#[tokio::test]
async fn releases_are_converted_and_saved_once() {
    let server = MockHttp::start(|_, _| Response::json(&release()));
    let discogs = provider(&server, Some("t"));
    let release = discogs.lookup_release("249504").await.unwrap();
    assert_eq!(release.artist.name, "Low");
    assert_eq!(release.artist.external_id.as_deref(), Some("66852"));
    let group = release.release_group.external_id.as_deref();
    assert_eq!(group, Some("4300"));
    assert_eq!(release.release_date.as_deref(), Some("2002-09"));
    assert_eq!(release.barcode.as_deref(), Some("796441805215"));
    assert_eq!(release.format.as_deref(), Some("Vinyl"));
    assert_eq!(release.label.as_deref(), Some("Kranky"));
    assert_eq!(release.country.as_deref(), Some("US"));
    let tracks: Vec<_> = release
        .tracks
        .iter()
        .map(|t| {
            (
                t.disc_number,
                t.position,
                t.title.as_str(),
                t.recording.duration_ms,
            )
        })
        .collect();
    assert_eq!(
        tracks,
        [
            (1, 1, "Amazing Grace", Some(299_000)),
            (1, 2, "Canada", Some(225_000)),
            (1, 3, "Suite", Some(540_000)),
            (2, 1, "Allegro", Some(3_723_000)),
            (2, 2, "Largo", None),
        ]
    );
    let guest = release.tracks[1].recording.artist.as_ref().unwrap();
    assert_eq!(guest.name, "Someone");
    assert_eq!(release.tracks[0].recording.artist, None);

    let mut store = DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap();
    let saved = save_catalog_release(&mut store.library(), "discogs", &release).unwrap();
    let root = store.root_hash().unwrap();
    let again = save_catalog_release(&mut store.library(), "discogs", &release).unwrap();
    assert_eq!((again, store.root_hash().unwrap()), (saved.clone(), root));
    let library = store.library();
    assert_eq!(library.list::<Track>().unwrap().len(), 5);
    let group = library.find_by_external_id::<ReleaseGroup>("discogs", "4300");
    assert_eq!(group.unwrap(), Some(saved.release_group));
}

#[tokio::test]
async fn sparse_releases_are_accepted() {
    let server = MockHttp::start(|_, _| {
        Response::json(&json!({ "id": 5, "title": "Mix", "year": 0, "released": "",
            "artists": [{ "id": 194, "name": "Various" }],
            "tracklist": [{ "position": "", "title": "One", "duration": "" }] }))
    });
    let release = provider(&server, Some("t"))
        .lookup_release("5")
        .await
        .unwrap();
    assert_eq!(release.artist.name, "Various Artists");
    let group = release.release_group.external_id.as_deref();
    assert_eq!(group, Some("release:5"));
    assert_eq!(
        (release.release_date, release.barcode, release.format),
        (None, None, None)
    );
    assert_eq!(release.tracks.len(), 1);
}

#[tokio::test]
async fn limits_are_respected() {
    let server = MockHttp::start(|_, count| match count {
        0 => Response::status(429, &json!({ "message": "too fast" }))
            .with_headers("retry-after: 2\r\nx-discogs-ratelimit-remaining: 0\r\n"),
        _ => Response::json(&release()),
    });
    let release = provider(&server, Some("t")).lookup_release("249504").await;
    assert_eq!(release.unwrap().title, "Trust");
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn problems_are_explained() {
    let server = MockHttp::start(|request, _| match request.target.as_str() {
        "/releases/1" => Response::status(404, &json!({ "message": "Release not found." })),
        _ => Response::status(401, &json!({ "message": "You must authenticate." })),
    });
    for token in [None, Some(" "), Some("line\nbreak")] {
        let discogs = provider(&server, token);
        assert!(!discogs.is_configured());
        let search = discogs.search_releases(&query("Low")).await.unwrap_err();
        let lookup = discogs.lookup_release("1").await.unwrap_err();
        for error in [search.to_string(), lookup.to_string()] {
            assert!(error.contains("DSOT_DISCOGS_TOKEN"), "{error}");
            assert!(error.contains("[catalog.discogs]"), "{error}");
        }
    }
    assert!(server.requests().is_empty());

    let discogs = provider(&server, Some("wr0ng"));
    let missing = discogs.lookup_release("1").await;
    assert!(matches!(missing, Err(DsotError::NotFound { .. })));
    let denied = discogs.lookup_release("2").await.unwrap_err().to_string();
    assert!(denied.contains("access denied"), "{denied}");
    assert!(!denied.contains("wr0ng"));
    assert_eq!(server.requests().len(), 2, "neither is worth a retry");
}
