//! Artists of all catalogs, played by local servers.

#![cfg(test)]

#[allow(dead_code, reason = "shared with other tests")]
#[path = "common/http.rs"]
mod http;

use dsot_core::catalog::{
    CatalogArtistQuery, CatalogProvider, DeezerCatalogProvider, DiscogsCatalogProvider,
    MusicBrainzCatalogProvider, RequestPolicy,
};
use dsot_core::config::{DeezerConfig, DiscogsConfig, MusicBrainzConfig, Secret};
use dsot_core::musicbrainz::LiveProvider;
use dsot_core::{DsotError, ErrorKind};
use http::{MockHttp, Response};
use serde_json::json;

const MBID: &str = "66c662b6-6e2f-4930-8610-912e24c63ed1";

fn query() -> CatalogArtistQuery {
    CatalogArtistQuery {
        name: "AC/DC".into(),
        limit: 5,
    }
}

#[tokio::test]
async fn deezer_knows_the_name() {
    let server = MockHttp::start(|request, _| {
        let artist = json!({ "id": 115, "name": "AC/DC", "nb_album": 40, "type": "artist" });
        Response::json(&match request.target.as_str() {
            "/artist/115" => artist,
            target if target.starts_with("/search/artist?") => json!({ "data": [artist] }),
            _ => json!({ "error": { "type": "DataException", "message": "no data", "code": 800 } }),
        })
    });
    let config = DeezerConfig {
        base_url: Some(server.url.clone()),
        ..Default::default()
    };
    let deezer = DeezerCatalogProvider::new(&config).with_policy(RequestPolicy::immediate());
    let found = deezer.search_artists(&query()).await.unwrap();
    let hit = (found[0].provider.as_str(), found[0].external_id.as_str());
    assert_eq!((hit, found[0].name.as_str()), (("deezer", "115"), "AC/DC"));
    let artist = deezer.lookup_artist("115").await.unwrap();
    assert_eq!((artist.name.as_str(), artist.mbid), ("AC/DC", None));
    assert!(artist.aliases.is_empty());
    let missing = deezer.lookup_artist("116").await.unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    let invalid = deezer.lookup_artist("../album/1").await.unwrap_err();
    assert!(matches!(invalid, DsotError::InvalidId(_)));
    let expected = [
        "/search/artist?q=AC/DC&limit=5",
        "/artist/115",
        "/artist/116",
    ];
    assert_eq!(server.targets(), expected);
}

#[tokio::test]
async fn discogs_knows_other_spellings() {
    let server = MockHttp::start(|request, _| {
        if request.target == "/artists/84752" {
            let names = ["AC-DC", "ac/dc", "ACDC", "acdc"];
            let artist = json!({ "id": 84752, "name": "AC/DC (2)", "namevariations": names });
            return Response::json(&artist);
        }
        if request.target.starts_with("/database/search?") {
            let found = json!({ "id": 84752, "title": "AC/DC (2)", "type": "artist" });
            return Response::json(&json!({ "results": [found] }));
        }
        Response::status(404, &json!({ "message": "Artist not found." }))
    });
    let mut config = DiscogsConfig {
        base_url: Some(server.url.clone()),
        token: Some(Secret::new("t0ken")),
        ..Default::default()
    };
    let discogs = DiscogsCatalogProvider::new(&config).with_policy(RequestPolicy::immediate());
    let found = discogs.search_artists(&query()).await.unwrap();
    assert_eq!((found.len(), found[0].name.as_str()), (1, "AC/DC"));
    let artist = discogs.lookup_artist(&found[0].external_id).await.unwrap();
    assert_eq!(artist.aliases, ["AC-DC", "ACDC"]);
    let missing = discogs.lookup_artist("1").await.unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    let search = "/database/search?type=artist&q=AC/DC&per_page=5";
    assert_eq!(server.targets()[0], search);

    config.token = None;
    let discogs = DiscogsCatalogProvider::new(&config);
    assert!(discogs.search_artists(&query()).await.is_err());
    assert!(discogs.lookup_artist("84752").await.is_err());
    assert_eq!(
        server.targets().len(),
        3,
        "nothing is asked without a token"
    );
}

/// The only test here with MusicBrainz, whose address is set once per process.
#[tokio::test]
async fn musicbrainz_knows_the_most() {
    let server = MockHttp::start(|request, _| {
        let alias = |name: &str| json!({ "name": name, "sort-name": name, "locale": null });
        let mut artist = json!({ "id": MBID, "name": "AC/DC", "sort-name": "AC/DC",
            "disambiguation": "Australian hard rock band" });
        if request.target.starts_with(&format!("/ws/2/artist/{MBID}?")) {
            artist["aliases"] = json!([alias("ACDC"), alias("Acca Dacca"), alias("AC/DC")]);
            return Response::json(&artist);
        }
        artist["disambiguation"] = json!("");
        Response::json(
            &json!({ "created": "2026-01-01T00:00:00Z", "count": 1, "offset": 0,
            "artists": [artist] }),
        )
    });
    let config = MusicBrainzConfig {
        base_url: Some(server.url.clone()),
        ..Default::default()
    };
    let provider = LiveProvider::new(&config).unwrap();
    let musicbrainz = MusicBrainzCatalogProvider::new(provider);
    let found = musicbrainz.search_artists(&query()).await.unwrap();
    assert_eq!(found[0].mbid, Some(MBID.parse().unwrap()));
    assert_eq!(found[0].disambiguation, None);
    let artist = musicbrainz.lookup_artist(MBID).await.unwrap();
    assert_eq!(artist.sort_name.as_deref(), Some("AC/DC"));
    assert_eq!(
        artist.disambiguation.as_deref(),
        Some("Australian hard rock band")
    );
    assert_eq!(artist.aliases, ["ACDC", "Acca Dacca"]);
    assert!(musicbrainz.lookup_artist("115").await.is_err());
    let targets = server.targets();
    assert!(
        targets[0].contains("query=artist:(ac dc) OR alias:(ac dc)"),
        "{targets:?}"
    );
    assert!(targets[1].contains("inc=aliases"), "{targets:?}");
    assert_eq!(targets.len(), 2);
}
