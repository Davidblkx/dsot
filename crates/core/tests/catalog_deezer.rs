//! Deezer, played by a local server.

#![cfg(test)]

#[allow(dead_code, reason = "shared with other tests")]
#[cfg(test)]
#[path = "common/http.rs"]
mod http;

use dsot_core::DsotError;
use dsot_core::catalog::{
    CatalogProvider, CatalogSearchQuery, DeezerCatalogProvider, RequestPolicy, save_catalog_release,
};
use dsot_core::config::DeezerConfig;
use dsot_core::model::{ExternalId, Recording, ReleaseGroupType, Track};
use dsot_core::storage::DsotStore;
use dsot_core::sync::NodeId;
use http::{MockHttp, Response};
use serde_json::{Value, json};
use uuid::Uuid;

fn provider(server: &MockHttp) -> DeezerCatalogProvider {
    let config = DeezerConfig {
        base_url: Some(server.url.clone()),
        ..Default::default()
    };
    DeezerCatalogProvider::new(&config).with_policy(RequestPolicy::immediate())
}

fn query(album: &str, artist: Option<&str>) -> CatalogSearchQuery {
    CatalogSearchQuery {
        album: album.into(),
        artist: artist.map(Into::into),
        limit: 25,
    }
}

fn quota() -> Value {
    json!({ "error": { "type": "Exception", "message": "Quota limit exceeded", "code": 4 } })
}

fn no_data() -> Value {
    json!({ "error": { "type": "DataException", "message": "no data", "code": 800 } })
}

/// The tracks of an album embed neither positions nor ISRCs.
fn album() -> Value {
    json!({
        "id": 302127, "title": "Hits", "upc": "724384960650", "label": "Kranky",
        "nb_tracks": 3, "release_date": "2002-09-24", "record_type": "compile",
        "artist": { "id": 5080, "name": "Various Artists" },
        "tracks": { "data": [{ "id": 11, "title": "Canada", "duration": 225,
                               "artist": { "id": 1, "name": "Low" } }] }
    })
}

fn tracks() -> Value {
    let track = |id: u32, disc: u32, position: u32, title: &str, artist: Value| {
        json!({ "id": id, "title": title, "duration": 225, "isrc": format!("USSUB02000{id}"),
                "disk_number": disc, "track_position": position, "artist": artist })
    };
    let low = json!({ "id": 1, "name": "Low" });
    json!({ "data": [
        track(11, 1, 1, "Canada", low.clone()),
        track(12, 1, 2, "Silence", json!({ "id": 5080, "name": "Various Artists" })),
        track(13, 2, 1, "Two-Step", low),
    ], "total": 3 })
}

fn respond(target: &str) -> Response {
    Response::json(&match target {
        "/album/302127" => album(),
        target if target.starts_with("/album/302127/tracks?") => tracks(),
        _ => no_data(),
    })
}

#[tokio::test]
async fn albums_are_found_by_name() {
    let server = MockHttp::start(|request, _| {
        let found = json!({ "id": 1, "title": "The Wall", "nb_tracks": 26,
                            "record_type": "album", "artist": { "id": 860, "name": "Pink Floyd" } });
        let is_loose = !request.target.contains('"');
        let data = if is_loose { vec![found] } else { vec![] };
        Response::json(&json!({ "data": data, "total": 0 }))
    });
    let query = query("The \"Wall\" & more", Some("Pink Floyd"));
    let found = provider(&server).search_releases(&query).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].external_id.as_str(), found[0].track_count),
        ("1", Some(26))
    );
    assert_eq!(found[0].artist.as_deref(), Some("Pink Floyd"));
    let expected = [
        "/search/album?q=artist:\"Pink Floyd\" album:\"The  Wall  & more\"&limit=25",
        "/search/album?q=Pink Floyd The  Wall  & more&limit=25",
    ];
    assert_eq!(server.targets(), expected);
    // Names would be translated otherwise.
    let headers = &server.requests()[0].headers;
    assert!(headers.contains(&"accept-language: en".to_string()));
}

#[tokio::test]
async fn albums_are_complete_and_saved_once() {
    let server = MockHttp::start(|request, _| respond(&request.target));
    let release = provider(&server).lookup_release("302127").await.unwrap();
    assert_eq!(
        (release.external_id.as_str(), release.mbid),
        ("302127", None)
    );
    assert_eq!(release.barcode.as_deref(), Some("724384960650"));
    assert_eq!(release.label.as_deref(), Some("Kranky"));
    assert_eq!(release.release_date.as_deref(), Some("2002-09-24"));
    let kind = release.release_group.primary_type.clone();
    assert_eq!(kind, Some(ReleaseGroupType::Compilation));
    let places: Vec<_> = release
        .tracks
        .iter()
        .map(|t| (t.disc_number, t.position))
        .collect();
    assert_eq!(places, [(1, 1), (1, 2), (2, 1)]);
    let recording = &release.tracks[0].recording;
    assert_eq!(recording.duration_ms, Some(225_000));
    assert_eq!(recording.isrc.as_deref(), Some("USSUB0200011"));
    assert_eq!(recording.artist.as_ref().unwrap().name, "Low");
    assert_eq!(
        release.tracks[1].recording.artist, None,
        "that of the album"
    );

    let mut store = DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap();
    let saved = save_catalog_release(&mut store.library(), "deezer", &release).unwrap();
    let root = store.root_hash().unwrap();
    let again = save_catalog_release(&mut store.library(), "deezer", &release).unwrap();
    assert_eq!((again, store.root_hash().unwrap()), (saved, root));
    let library = store.library();
    assert_eq!(library.list::<Track>().unwrap().len(), 3);
    assert_eq!(library.list::<Recording>().unwrap().len(), 3);
    // Two artists, the release, and three tracks with their recordings.
    assert_eq!(library.list::<ExternalId>().unwrap().len(), 9);
}

#[tokio::test]
async fn long_track_lists_are_read_page_by_page() {
    let server = MockHttp::start(|request, _| {
        if request.target == "/album/302127" {
            return respond(&request.target);
        }
        let all = tracks();
        let index = request.target.rsplit_once('=').unwrap().1;
        let index: usize = index.parse().unwrap();
        let next = (index < 2).then_some("https://api.deezer.com/more");
        Response::json(&json!({ "data": [all["data"][index]], "next": next }))
    });
    let release = provider(&server).lookup_release("302127").await.unwrap();
    assert_eq!(release.tracks.len(), 3);
    assert_eq!(server.requests().len(), 4);

    let server = MockHttp::start(|request, _| match request.target.as_str() {
        "/album/302127" => Response::json(&album()),
        _ => Response::json(&json!({ "data": [] })),
    });
    let error = provider(&server).lookup_release("302127").await;
    let error = error.unwrap_err().to_string();
    assert!(error.contains("incomplete"), "{error}");
}

#[tokio::test]
async fn busy_servers_are_asked_again() {
    let server = MockHttp::start(|request, count| match count {
        0 => Response::json(&quota()),
        1 => Response::status(429, &json!({})).with_headers("retry-after: 1\r\n"),
        2 => Response::status(502, &json!("bad gateway")),
        _ => respond(&request.target),
    });
    let release = provider(&server).lookup_release("302127").await.unwrap();
    assert_eq!(release.title, "Hits");
    assert_eq!(server.requests().len(), 5);

    let server = MockHttp::start(|_, _| Response::json(&quota()));
    let error = provider(&server)
        .lookup_release("302127")
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("Quota limit exceeded"),
        "{error}"
    );
    assert_eq!(server.requests().len(), 4);
}

#[tokio::test]
async fn missing_albums_fail_at_once() {
    for status in [200, 404] {
        let server = MockHttp::start(move |_, _| Response::status(status, &no_data()));
        let error = provider(&server).lookup_release("1").await.unwrap_err();
        assert!(matches!(error, DsotError::NotFound { ref id, .. } if id == "1"));
        assert_eq!(server.requests().len(), 1);
        for invalid in ["", "abc", "1/tracks", "../1"] {
            let error = provider(&server).lookup_release(invalid).await;
            assert!(matches!(error, Err(DsotError::InvalidId(_))));
        }
        assert_eq!(server.requests().len(), 1);
    }
}
