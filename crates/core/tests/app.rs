//! The application as user interfaces use it.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of the importer")]
#[path = "common/audio.rs"]
mod audio;
#[allow(dead_code, reason = "shared with the tests of the importer")]
#[path = "common/catalog.rs"]
mod catalog;

use std::path::PathBuf;

use catalog::{FakeCatalog, chain, id, release};
use dsot_core::DsotError;
use dsot_core::app::*;
use dsot_core::config::{ConfigLoadOptions, ConfigPatch};
use dsot_core::model::{Artist, EntityId, InboxKind, InboxStatus};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Setup {
    dir: TempDir,
    app: App,
}

impl Setup {
    fn new(catalogs: &[&FakeCatalog]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("music");
        std::fs::create_dir(&music).unwrap();
        let config = dir.path().join("config.toml");
        let text = format!(
            "data_dir = '{}'\n# mine\n[device]\nname = \"desk\"\n[network]\nrelay_enabled = false\n\
             [storage.local.default]\npath = '{}'\n",
            dir.path().join("data").display(),
            music.display()
        );
        std::fs::write(&config, text).unwrap();
        let sources = ConfigLoadOptions {
            os_config_path: Some(config),
            ..Default::default()
        };
        let app = App::open_with_catalogs(sources, chain(catalogs)).unwrap();
        Self { dir, app }
    }

    fn downloads(&self) -> PathBuf {
        let dir = self.dir.path().join("downloads");
        audio::write_track(&dir.join("a.wav"), 1, "1", "Amazing Grace");
        audio::write_track(&dir.join("b.wav"), 2, "2", "Canada");
        dir
    }
}

fn patch(value: Value) -> ConfigPatch {
    serde_json::from_value(value).unwrap()
}

fn trust() -> FakeCatalog {
    FakeCatalog::with([release(1, "Low", "Trust", &[&["Amazing Grace", "Canada"]])])
}

#[tokio::test]
async fn library_entries_are_created_described_and_deleted() {
    let app = Setup::new(&[]).app;
    let input = ArtistInput {
        name: " Low ".into(),
        sort_name: Some(" ".into()),
        ..Default::default()
    };
    let artist = app.create_artist(input).await.unwrap();
    assert_eq!((artist.name.as_str(), &artist.sort_name), ("Low", &None));
    let blank = app.create_artist(ArtistInput::default()).await;
    assert!(matches!(blank, Err(DsotError::InvalidInput(_))));

    let input = json!({ "artist_id": artist.id, "title": "Trust", "primary_type": "album" });
    let group = app.create_release_group(serde_json::from_value(input).unwrap());
    let group = group.await.unwrap();
    let input = json!({ "release_group_id": group.id, "title": "Trust", "format": "CD" });
    let release = app.create_release(serde_json::from_value(input).unwrap());
    let release = release.await.unwrap();
    let recording = app
        .create_recording(RecordingInput {
            title: "Canada".into(),
            artist_id: Some(artist.id),
            duration_ms: Some(1000),
            ..Default::default()
        })
        .await
        .unwrap();
    let input = json!({ "release_id": release.id, "recording_id": recording.id, "position": 2 });
    app.create_track(serde_json::from_value(input).unwrap())
        .await
        .unwrap();

    let details = app.release(release.id).await.unwrap();
    assert_eq!(details.artist.as_ref(), Some(&artist));
    let track = &details.tracks[0];
    assert_eq!(
        (track.track.title.as_str(), track.track.disc_number),
        ("Canada", 1)
    );
    assert_eq!((track.duration_ms, &track.artist), (Some(1000), &None));
    let filter = ReleaseFilter {
        artist: Some(artist.id),
        release_group: None,
    };
    assert_eq!(app.releases(filter).await.unwrap()[0], release);
    let found = app.recording(recording.id).await.unwrap();
    assert_eq!(found.releases, [release]);
    assert_eq!(app.search("cana".into()).await.unwrap().tracks.len(), 1);

    app.add_artist_alias(artist.id, "LOW".into()).await.unwrap();
    let change = ArtistPatch {
        disambiguation: Some("Duluth".into()),
        ..Default::default()
    };
    app.update_artist(artist.id, change).await.unwrap();
    let details = app.artist(artist.id).await.unwrap();
    assert_eq!(
        (details.aliases.len(), details.release_groups.len()),
        (1, 1)
    );
    assert_eq!(details.artist.disambiguation.as_deref(), Some("Duluth"));
    app.delete::<Artist>(artist.id).await.unwrap();
    let missing = app.artist(artist.id).await;
    assert!(matches!(missing, Err(DsotError::NotFound { .. })));
}

#[tokio::test]
async fn every_catalog_is_searched_and_failures_are_reported() {
    let broken = FakeCatalog {
        name: "deezer",
        broken: Some(500),
        ..Default::default()
    };
    let app = Setup::new(&[&broken, &trust()]).app;
    let request = |provider: Option<&str>| CatalogSearchRequest {
        q: "Trust".into(),
        provider: provider.map(str::to_string),
        ..Default::default()
    };
    let report = app.catalog_search(request(None)).await.unwrap();
    assert_eq!(report.results[0].provider, "musicbrainz");
    assert_eq!(report.problems[0].provider, "deezer");
    assert!(app.catalog_search(request(Some("deezer"))).await.is_err());

    let imported = app.catalog_import(&id(1)).await.unwrap();
    assert_eq!(
        (imported.artist.name.as_str(), imported.track_count),
        ("Low", 2)
    );
    let again = app.catalog_import(&format!("mb:{}", id(1))).await.unwrap();
    assert_eq!(again.release.id, imported.release.id);
}

#[tokio::test]
async fn albums_go_through_the_inbox_into_the_library() {
    let twins = catalog::twins("Low", "Trust", &["Amazing Grace", "Canada"]);
    let setup = Setup::new(&[&twins]);
    let app = &setup.app;
    let request = |release_id: Option<String>| ImportRequest {
        path: setup.downloads(),
        release_id,
        ..Default::default()
    };
    let report = app.import_directory(request(None)).await.unwrap();
    assert_eq!((report.imported.len(), report.inbox.len()), (0, 1));
    let waiting = app.inbox(Some(InboxStatus::Pending)).await.unwrap();
    let album = waiting[0].album.clone().unwrap();
    assert!(album.is_here && album.source_dir == setup.downloads());
    assert_eq!(album.suggestions.len(), 2);

    let chosen = album.suggestions[0].clone();
    let report = app.import_directory(request(Some(chosen))).await.unwrap();
    assert_eq!(report.imported.len(), 1);
    assert_eq!(app.inbox(Some(InboxStatus::Pending)).await.unwrap(), []);

    let files = app.files(FileFilter::default()).await.unwrap();
    assert_eq!(
        (files.len(), files[0].volumes.as_slice()),
        (2, &["default".to_string()][..])
    );
    let elsewhere = FileFilter {
        volume: Some("usb".into()),
        recording_id: None,
    };
    assert!(app.files(elsewhere).await.unwrap().is_empty());
    let pinned = app.pin_file(files[0].asset.id, true).await.unwrap();
    assert!(pinned.pinned && pinned.local_files[0].path.as_ref().unwrap().is_file());
    assert!(!app.unpin_file(files[0].asset.id).await.unwrap().pinned);

    let status = app.storage_status().await.unwrap();
    let default = status.iter().find(|row| row.name == "default").unwrap();
    assert!(default.health.is_available() && default.file_count == Some(2));
    let scan = app.scan(ScanRequest::default()).await.unwrap();
    assert_eq!((scan.scanned, scan.unchanged), (2, 2));
    let organized = app.organize(OrganizeRequest::default()).await.unwrap();
    assert_eq!((organized.report.moved, organized.report.unchanged), (0, 2));
    assert_eq!(app.cache_prune(None).await.unwrap().evicted, 0);
    let relative = ImportRequest {
        path: "music".into(),
        ..Default::default()
    };
    let error = app.import_directory(relative).await.unwrap_err();
    assert!(matches!(error, DsotError::InvalidInput(_)));
}

#[tokio::test]
async fn notes_are_captured_and_resolved() {
    let app = Setup::new(&[]).app;
    let note = app.create_inbox_item(InboxKind::Note, "buy Trust").await;
    let note = note.unwrap();
    assert_eq!(note.album, None);
    let target = EntityId::new();
    let resolved = app.resolve_inbox_item(note.item.id, target).await.unwrap();
    assert_eq!(resolved.item.resolved_id, Some(target));
    app.fail_inbox_item(note.item.id).await.unwrap();
    assert_eq!(app.inbox(Some(InboxStatus::Failed)).await.unwrap().len(), 1);
    let reopened = app.reopen_inbox_item(note.item.id).await.unwrap();
    assert_eq!(reopened.item.status, InboxStatus::Pending);
    assert!(app.create_inbox_item(InboxKind::Note, " ").await.is_err());
}

#[tokio::test]
async fn settings_change_while_running() {
    let setup = Setup::new(&[]);
    let app = &setup.app;
    let usb = setup.dir.path().join("usb");
    std::fs::create_dir(&usb).unwrap();
    let change = app
        .patch_config(patch(json!({
            "storage": { "local": { "usb": { "path": usb } } },
            "catalog": { "providers": ["deezer"], "discogs": { "token": "s3cret" } },
        })))
        .await
        .unwrap();
    assert!(!change.restart_required);
    let shown = serde_json::to_string(&change).unwrap();
    assert!(!shown.contains("s3cret") && shown.contains("config.toml"));
    let status = app.storage_status().await.unwrap();
    assert!(status.iter().any(|row| row.name == "usb"));
    let discogs = app
        .catalog_providers()
        .into_iter()
        .find(|p| p.name == "discogs");
    assert!(
        discogs
            .unwrap()
            .reason
            .unwrap()
            .contains("only used when named")
    );

    let change = app.patch_config(patch(json!({ "http": { "bind": "[::1]:1" } })));
    assert!(change.await.unwrap().restart_required);
    let error = app
        .patch_config(patch(json!({ "http": { "bind": "x" } })))
        .await;
    assert!(matches!(error, Err(DsotError::ConfigRejected(_))));
    assert_eq!(app.config_view().config.http.bind, "[::1]:1");
    let text = std::fs::read_to_string(setup.dir.path().join("config.toml")).unwrap();
    assert!(text.contains("# mine") && !text.contains("s3cret"));
}

#[tokio::test]
async fn devices_pair_and_sync() {
    let (a, b) = (Setup::new(&[]).app, Setup::new(&[]).app);
    assert!(matches!(a.invite().await, Err(DsotError::Offline(_))));
    a.start_network().await.unwrap();
    b.start_network().await.unwrap();
    let artist = ArtistInput {
        name: "Low".into(),
        ..Default::default()
    };
    a.create_artist(artist).await.unwrap();
    let info = a.device_info().await.unwrap();
    assert!(info.online && !info.addresses.is_empty());

    let report = b.pair(&a.invite().await.unwrap(), false).await.unwrap();
    assert_eq!(report.device.endpoint_id, info.endpoint_id);
    assert!(report.sync.stats.unwrap().cells_received > 0);
    assert_eq!(b.list::<Artist>().await.unwrap().len(), 1);
    assert_eq!(a.devices().await.unwrap().len(), 1);

    b.stop_network().await.unwrap();
    assert!(matches!(b.sync(None).await, Err(DsotError::Offline(_))));
    b.unpair(info.endpoint_id).await.unwrap();
    assert!(b.devices().await.unwrap().is_empty());
    let nobody = b.unpair("nobody".into()).await;
    assert!(matches!(nobody, Err(DsotError::NotFound { .. })));
    a.stop_network().await.unwrap();
}
