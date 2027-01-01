//! The releases of an album at MusicBrainz, played by a local server.

#![cfg(test)]

#[allow(dead_code, reason = "shared with other tests")]
#[path = "common/http.rs"]
mod http;

use dsot_core::catalog::{CatalogProvider, MusicBrainzCatalogProvider};
use dsot_core::config::MusicBrainzConfig;
use dsot_core::musicbrainz::LiveProvider;
use http::{MockHttp, Response};
use serde_json::json;

const GROUP: &str = "f5093c06-23e3-404f-aeaa-40f72885ee3a";

/// The address of MusicBrainz is set once per process, so this is the only
/// test in here.
#[tokio::test]
async fn all_pages_of_an_album_are_listed() {
    let server = MockHttp::start(|request, _| {
        let release = |n: u32| {
            json!({ "id": format!("{n:08}-0000-4000-8000-000000000000"), "title": "Trust",
                "date": "2002-09-24", "country": "US", "barcode": null,
                "label-info": [{ "catalog-number": "krank052",
                                 "label": { "id": "l", "name": "Kranky" } }],
                "media": [{ "position": 1, "format": "CD", "track-count": 13, "title": "" },
                          { "position": 2, "format": "DVD", "track-count": 2 }] })
        };
        let page = if request.target.contains("&offset=100&") {
            100..130
        } else {
            0..100
        };
        let releases: Vec<_> = page.map(release).collect();
        Response::json(&json!({ "release-count": 130, "release-offset": 0, "releases": releases }))
    });
    let config = MusicBrainzConfig {
        base_url: Some(server.url.clone()),
        ..Default::default()
    };
    let musicbrainz = MusicBrainzCatalogProvider::new(LiveProvider::new(&config).unwrap());
    let found = musicbrainz.list_group_releases(GROUP.parse().unwrap());
    let found = found.await.unwrap();
    assert_eq!(found.len(), 130);
    let last = found.last().unwrap();
    assert_eq!(last.external_id, "00000129-0000-4000-8000-000000000000");
    assert_eq!(last.track_count, Some(15));
    let known = [&last.country, &last.format, &last.label].map(Option::as_deref);
    assert_eq!(known, [Some("US"), Some("CD + DVD"), Some("Kranky")]);
    let page = |offset: u32| {
        format!(
            "/ws/2/release?release-group={GROUP}&inc=media labels&limit=100&offset={offset}&fmt=json"
        )
    };
    assert_eq!(server.targets(), [page(0), page(100)]);
}
