//! Merging and completing artists as user interfaces do it.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of the importer")]
#[path = "common/audio.rs"]
mod audio;
#[allow(dead_code, reason = "shared with the tests of the importer")]
#[path = "common/catalog.rs"]
mod catalog;

use catalog::{FakeCatalog, acdc, chain, id};
use dsot_core::DsotError;
use dsot_core::app::*;
use dsot_core::config::ConfigLoadOptions;
use dsot_core::model::{Artist, EntityId, Recording};
use tempfile::TempDir;

fn open(catalogs: &[&FakeCatalog]) -> (TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    let (data, music) = (dir.path().join("data"), dir.path().join("music"));
    std::fs::create_dir(&music).unwrap();
    let text = format!("data_dir = {data:?}\n[storage.local.default]\npath = {music:?}\n");
    std::fs::write(&config, text).unwrap();
    let sources = ConfigLoadOptions {
        os_config_path: Some(config),
        ..Default::default()
    };
    let app = App::open_with_catalogs(sources, chain(catalogs)).unwrap();
    (dir, app)
}

async fn add(app: &App, name: &str) -> Artist {
    let input = ArtistInput {
        name: name.into(),
        ..Default::default()
    };
    app.create_artist(input).await.unwrap()
}

fn search(provider: Option<&str>) -> CatalogArtistSearchRequest {
    CatalogArtistSearchRequest {
        query: "acdc".into(),
        provider: provider.map(Into::into),
        limit: None,
    }
}

#[tokio::test]
async fn files_of_a_merged_artist_are_not_a_new_one() {
    let (dir, app) = open(&[]);
    let file = |name: &str| dir.path().join("music").join(name);
    audio::write_track(&file("a.wav"), 1, "1", "Amazing Grace");
    app.scan(ScanRequest::default()).await.unwrap();
    let source = app.list_artist_summaries().await.unwrap().remove(0);
    assert_eq!(
        (source.artist.name.as_str(), source.release_count),
        ("Low", 1)
    );
    let target = add(&app, "LÖW").await;
    let duplicates = app.duplicate_artist_groups().await.unwrap();
    assert_eq!((duplicates.len(), duplicates[0].key.as_str()), (1, "low"));

    let before = std::fs::read(file("a.wav")).unwrap();
    let request = MergeArtistsRequest {
        target_id: target.id,
        source_ids: vec![source.artist.id],
    };
    let report = app.merge_artists(request).await.unwrap();
    assert_eq!(
        (report.release_groups_moved, report.recordings_moved),
        (1, 1)
    );
    assert_eq!(std::fs::read(file("a.wav")).unwrap(), before);
    assert!(app.duplicate_artist_groups().await.unwrap().is_empty());

    // Its tags still name the other one.
    audio::write_track(&file("b.wav"), 2, "2", "Canada");
    app.scan(ScanRequest::default()).await.unwrap();
    let artists = app.list_artist_summaries().await.unwrap();
    assert_eq!((artists.len(), artists[0].release_count), (1, 1));
    let recordings = app.list::<Recording>().await.unwrap();
    assert_eq!(recordings.len(), 2);
    assert!(recordings.iter().all(|r| r.artist_id == Some(target.id)));
}

#[tokio::test]
async fn catalogs_that_answer_are_enough() {
    let musicbrainz = FakeCatalog {
        artists: vec![acdc()],
        ..Default::default()
    };
    let discogs = FakeCatalog {
        name: "discogs",
        broken: Some(503),
        ..Default::default()
    };
    let (_dir, app) = open(&[&discogs, &musicbrainz]);
    let report = app.search_catalog_artists(search(None)).await.unwrap();
    assert_eq!((report.results.len(), report.errors.len()), (1, 1));
    assert_eq!(report.errors[0].provider, "discogs");
    let hit = &report.results[0];
    let details = app.lookup_catalog_artist(&hit.provider, &hit.external_id);
    assert_eq!(details.await.unwrap(), acdc());

    let failed = app.search_catalog_artists(search(Some("discogs"))).await;
    assert!(matches!(failed, Err(DsotError::Network(_))));
    let blank = CatalogArtistSearchRequest::default();
    let blank = app.search_catalog_artists(blank).await;
    assert!(matches!(blank, Err(DsotError::InvalidInput(_))));
    assert!(app.lookup_catalog_artist("bogus", "1").await.is_err());
}

#[tokio::test]
async fn only_what_was_chosen_is_changed() {
    let (_dir, app) = open(&[]);
    let artist = add(&app, "AC/DC").await;
    let request = EnrichArtistRequest {
        disambiguation: Some("Band".into()),
        mbid: Some(id(3).parse().unwrap()),
        add_aliases: ["ACDC", " ", "ac/dc", "acdc"].map(String::from).to_vec(),
        external_id: Some(ExternalIdInput {
            provider: "Deezer".into(),
            external_id: "115".into(),
        }),
        ..Default::default()
    };
    let report = app.enrich_artist(artist.id, request.clone()).await.unwrap();
    let expected = Artist {
        disambiguation: Some("Band".into()),
        mbid: Some(id(3).parse().unwrap()),
        ..artist.clone()
    };
    assert_eq!(report.artist, expected);
    assert_eq!((report.aliases_added, report.external_id_added), (1, true));
    let again = app.enrich_artist(artist.id, request.clone()).await.unwrap();
    assert_eq!((again.aliases_added, again.external_id_added), (0, false));

    let renamed = EnrichArtistRequest {
        name: Some("Bon Scott & Co".into()),
        ..Default::default()
    };
    let report = app.enrich_artist(artist.id, renamed).await.unwrap();
    assert_eq!(report.aliases_added, 1, "the old name");
    let back = EnrichArtistRequest {
        name: Some("AC/DC".into()),
        ..Default::default()
    };
    app.enrich_artist(artist.id, back).await.unwrap();

    let missing = app.enrich_artist(EntityId::new(), request).await;
    assert!(matches!(missing, Err(DsotError::NotFound { .. })));
    for request in [
        EnrichArtistRequest {
            name: Some(" ".into()),
            ..Default::default()
        },
        EnrichArtistRequest {
            name: Some("New".into()),
            external_id: Some(ExternalIdInput {
                provider: "deezer".into(),
                external_id: " ".into(),
            }),
            ..Default::default()
        },
    ] {
        let invalid = app.enrich_artist(artist.id, request).await;
        assert!(matches!(invalid, Err(DsotError::InvalidInput(_))));
    }
    assert_eq!(app.artist(artist.id).await.unwrap().artist, expected);
}
