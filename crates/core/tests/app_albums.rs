//! Albums, composers and virtual editions as user interfaces use them.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of the importer")]
#[path = "common/audio.rs"]
mod audio;
#[allow(dead_code, reason = "shared with the tests of the importer")]
#[path = "common/catalog.rs"]
mod catalog;

use catalog::{FakeCatalog, chain, id, release};
use dsot_core::DsotError;
use dsot_core::app::*;
use dsot_core::catalog::CatalogRelease;
use dsot_core::config::ConfigLoadOptions;
use dsot_core::model::{EntityId, Recording, Release, ReleaseGroupType};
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
            "data_dir = '{}'\n[network]\nrelay_enabled = false\n[storage.local.default]\npath = '{}'\n",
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

    /// Import files of the anniversary edition, and return it.
    async fn anniversary(&self) -> ReleaseDetails {
        let downloads = self.dir.path().join("downloads");
        for (number, title) in (1..).zip(ANNIVERSARY) {
            let name = format!("{number}.wav");
            audio::write_track(&downloads.join(name), number, &number.to_string(), title);
        }
        let request = ImportRequest {
            path: downloads,
            release_id: Some(id(1)),
            ..Default::default()
        };
        let report = self.app.import_directory(request).await.unwrap();
        let release = report.imported[0].release_id.unwrap();
        self.app.release(release).await.unwrap()
    }
}

const ANNIVERSARY: [&str; 3] = ["So What", "So What (live)", "Blue in Green"];

fn edition(digit: u8, title: &str, date: Option<&str>, tracks: &[&str]) -> CatalogRelease {
    let mut release = release(digit, "Miles Davis", title, &[tracks]);
    release.release_date = date.map(str::to_string);
    release.release_group.mbid = Some(id(9).parse().unwrap());
    release.release_group.title = "Kind of Blue".into();
    release.release_group.first_release_year = Some(1959);
    release.release_group.primary_type = Some(ReleaseGroupType::Album);
    release
}

fn catalog() -> FakeCatalog {
    FakeCatalog::with([
        edition(1, "Kind of Blue (Deluxe)", Some("2009"), &ANNIVERSARY),
        edition(2, "Kind of Blue", None, &["So What"]),
        edition(3, "Kind of Blue", Some("1997"), &["So What"]),
        edition(
            4,
            "Kind of Blue",
            Some("1959-08-17"),
            &["So What", "Blue in Green", "All Blues"],
        ),
    ])
}

fn patch(value: Value) -> ReleaseGroupPatch {
    serde_json::from_value(value).unwrap()
}

/// What an interface sends after showing a preview.
fn accept(preview: &VirtualEditionPreview) -> CreateVirtualEditionRequest {
    let release = &preview.catalog_release;
    let tracks = preview.matches.iter().map(|found| VirtualTrackInput {
        disc_number: found.catalog_track.disc_number,
        position: found.catalog_track.position,
        title: found.catalog_track.title.clone(),
        recording_id: found.suggested_recording_id,
        duration_ms: found.catalog_track.recording.duration_ms,
    });
    CreateVirtualEditionRequest {
        title: release.title.clone(),
        release_date: release.release_date.clone(),
        mbid: release.mbid,
        provider: Some(preview.provider.clone()),
        external_id: Some(release.external_id.clone()),
        tracks: tracks.collect(),
        set_as_default: true,
        ..Default::default()
    }
}

#[tokio::test]
async fn the_original_edition_plays_the_files_of_the_deluxe_one() {
    let catalog = catalog();
    let setup = Setup::new(&[&catalog]);
    let app = &setup.app;
    let source = setup.anniversary().await;
    let album = source.release_group.clone().unwrap();
    assert_eq!(album.first_release_year, Some(1959));

    let report = app.edition_candidates(source.release.id).await.unwrap();
    assert!(report.problems.is_empty());
    let order: Vec<_> = report
        .candidates
        .iter()
        .map(|x| (x.release.external_id.clone(), x.in_library))
        .collect();
    let expected = [(4, false), (3, false), (1, true), (2, false)];
    assert_eq!(order, expected.map(|(digit, here)| (id(digit), here)));

    let files = app.files(FileFilter::default()).await.unwrap().len();
    let recordings = app.list::<Recording>().await.unwrap().len();
    let original = id(4);
    let preview = app.preview_virtual_edition(source.release.id, "musicbrainz", &original);
    let preview = preview.await.unwrap();
    let recording = |index: usize| Some(source.tracks[index].track.recording_id);
    let suggested = preview.matches.iter().map(|x| x.suggested_recording_id);
    let suggested: Vec<_> = suggested.collect();
    assert_eq!(suggested, [recording(0), recording(2), None]);
    assert_eq!(preview.matches[0].confidence, MatchConfidence::Exact);
    assert_eq!(preview.matches[2].confidence, MatchConfidence::Unmatched);
    assert_eq!(preview.source_tracks.len(), 3);

    let request = accept(&preview);
    let created = app.create_virtual_edition(source.release.id, request.clone());
    let created = created.await.unwrap();
    assert_eq!(created.derived_from, Some(source.release.clone()));
    assert_eq!(created.tracks.len(), 3);
    for (track, expected) in created.tracks.iter().zip([0, 2]) {
        let source = &source.tracks[expected];
        assert!(track.playable_asset_id.is_some());
        assert_eq!(track.playable_asset_id, source.playable_asset_id);
    }
    assert_eq!(created.tracks[2].playable_asset_id, None);
    let album = created.release_group.clone().unwrap();
    assert_eq!(album.default_release_id, Some(created.release.id));
    let editions: Vec<_> = created.editions.iter().map(|release| release.id).collect();
    assert_eq!(editions, [created.release.id, source.release.id]);
    assert_eq!(app.files(FileFilter::default()).await.unwrap().len(), files);
    let now = app.list::<Recording>().await.unwrap().len();
    assert_eq!(now, recordings + 1, "only the track nobody has");

    // Once is enough, and files keep the names of the release they are from.
    let again = app.create_virtual_edition(source.release.id, request);
    assert!(matches!(again.await, Err(DsotError::InvalidInput(_))));
    let organized = app.organize(OrganizeRequest::default()).await.unwrap();
    assert_eq!((organized.report.moved, organized.report.unchanged), (0, 3));
}

#[tokio::test]
async fn editions_that_make_no_sense_are_refused_completely() {
    let setup = Setup::new(&[&catalog()]);
    let app = &setup.app;
    let source = setup.anniversary().await.release.id;
    let preview = app.preview_virtual_edition(source, "mb", &id(4)).await;
    let good = accept(&preview.unwrap());
    let broken: [fn(&mut CreateVirtualEditionRequest); 6] = [
        |x| x.title = " ".into(),
        |x| x.tracks.clear(),
        |x| x.tracks[1].position = 1,
        |x| x.tracks[2].recording_id = Some(EntityId::new()),
        |x| x.provider = None,
        |x| x.tracks[0].title = String::new(),
    ];
    for change in broken {
        let mut request = good.clone();
        change(&mut request);
        assert!(app.create_virtual_edition(source, request).await.is_err());
    }
    assert_eq!(app.list::<Release>().await.unwrap().len(), 1);
    assert_eq!(app.list_albums().await.unwrap()[0].release_count, 1);
    let unknown = app
        .preview_virtual_edition(EntityId::new(), "mb", &id(4))
        .await;
    assert!(matches!(unknown, Err(DsotError::NotFound { .. })));
}

#[tokio::test]
async fn other_catalogs_help_when_musicbrainz_does_not() {
    let mut deezer = catalog();
    deezer.name = "deezer";
    deezer
        .releases
        .push(edition(5, "Blue Train", Some("1957"), &["Blue Train"]));
    let broken = FakeCatalog {
        broken: Some(503),
        ..catalog()
    };
    let setup = Setup::new(&[&broken, &deezer]);
    let app = &setup.app;
    // By its tags only, so the album is not known to any catalog.
    let imported = app.catalog_import(&format!("deezer:{}", id(1))).await;
    let source = imported.unwrap().release.id;
    let report = app.edition_candidates(source).await.unwrap();
    let years = report.candidates.iter().map(|x| &x.release.release_date);
    let years: Vec<_> = years.map(Option::as_deref).collect();
    assert_eq!(
        years,
        [Some("1959-08-17"), Some("1997"), Some("2009"), None]
    );
    assert!(report.candidates.iter().all(|x| x.provider == "deezer"));
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].provider, "musicbrainz");

    let alone = Setup::new(&[&broken]).app;
    let artist = json!({ "name": "Low" });
    let artist = alone.create_artist(serde_json::from_value(artist).unwrap());
    let group = json!({ "artist_id": artist.await.unwrap().id, "title": "Trust", "mbid": id(9) });
    let group = alone.create_release_group(serde_json::from_value(group).unwrap());
    let release = json!({ "release_group_id": group.await.unwrap().id, "title": "Trust" });
    let release = alone.create_release(serde_json::from_value(release).unwrap());
    let release = release.await.unwrap().id;
    assert!(alone.edition_candidates(release).await.is_err());
}

#[tokio::test]
async fn albums_are_edited() {
    let setup = Setup::new(&[&catalog()]);
    let app = &setup.app;
    let first = app.catalog_import(&id(3)).await.unwrap();
    let second = app.catalog_import(&id(4)).await.unwrap();
    let album = first.release_group.id;
    assert_eq!(second.release_group.id, album);
    let details = app.release_group(album).await.unwrap();
    assert_eq!(details.effective_release_id, None);
    assert_eq!(details.releases[0].id, second.release.id, "oldest first");

    let change = json!({ "first_release_year": 1960, "default_release_id": first.release.id,
        "primary_type": "live", "title": " Blue " });
    let changed = app
        .update_release_group(album, patch(change))
        .await
        .unwrap();
    assert_eq!(changed.title, "Blue");
    let details = app.release_group(album).await.unwrap();
    assert_eq!(details.effective_release_id, Some(first.release.id));
    assert_eq!(details.effective_year, Some(1960));
    let untouched = app.update_release_group(album, patch(json!({}))).await;
    assert_eq!(untouched.unwrap(), changed);
    let cleared = json!({ "first_release_year": null, "default_release_id": null });
    let cleared = app.update_release_group(album, patch(cleared)).await;
    let cleared = cleared.unwrap();
    let values = (cleared.first_release_year, cleared.default_release_id);
    assert_eq!(values, (None, None));
    let details = app.release_group(album).await.unwrap();
    assert_eq!(details.effective_year, Some(1959));

    let other = json!({ "artist_id": first.artist.id, "title": "Other" });
    let other = app.create_release_group(serde_json::from_value(other).unwrap());
    let other = other.await.unwrap();
    assert!(
        app.set_default_release(other.id, Some(first.release.id))
            .await
            .is_err()
    );
    for invalid in [json!({ "first_release_year": 59 }), json!({ "title": " " })] {
        let error = app.update_release_group(album, patch(invalid)).await;
        assert!(matches!(error, Err(DsotError::InvalidInput(_))));
    }
    let artist = app.artist(first.artist.id).await.unwrap();
    assert_eq!(artist.discography.live_albums.len(), 1);
    assert_eq!(artist.discography.albums.len(), 1, "of unknown type");
}

#[tokio::test]
async fn composers_are_kept_apart_from_artists() {
    let setup = Setup::new(&[&catalog()]);
    let app = &setup.app;
    let imported = app.catalog_import(&id(4)).await.unwrap();
    let album = imported.release_group.id;
    let input = |value: Value| serde_json::from_value::<ComposerInput>(value).unwrap();
    let evans = app.create_composer(input(json!({ "name": " Bill Evans ", "sort_name": "" })));
    let evans = evans.await.unwrap();
    assert_eq!(
        (evans.name.as_str(), &evans.sort_name),
        ("Bill Evans", &None)
    );
    let nameless = app.create_composer(input(json!({ "name": "" }))).await;
    assert!(matches!(nameless, Err(DsotError::InvalidInput(_))));
    let change = json!({ "sort_name": "Evans, Bill" });
    let change = app.update_composer(evans.id, serde_json::from_value(change).unwrap());
    let evans = change.await.unwrap();
    assert_eq!(evans.sort_name.as_deref(), Some("Evans, Bill"));

    let set = app
        .set_album_composers(album, vec![evans.id])
        .await
        .unwrap();
    assert_eq!(set, std::slice::from_ref(&evans));
    let details = app.composer(evans.id).await.unwrap();
    assert_eq!(
        details.albums[0].effective_release_id,
        Some(imported.release.id)
    );
    assert_eq!(
        app.release(imported.release.id).await.unwrap().composers,
        set
    );
    assert_eq!(app.search("evans".into()).await.unwrap().composers, set);
    assert_eq!(app.list_composers().await.unwrap()[0].album_count, 1);
    app.delete_composer(evans.id).await.unwrap();
    assert!(app.release_group(album).await.unwrap().composers.is_empty());
    assert!(app.composer(evans.id).await.is_err());
}
