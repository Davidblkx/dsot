//! Importing folders of files into a managed volume.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::catalog::{FakeCatalog, id, release, twins};
use common::{Device, audio};
use dsot_core::DsotError;
use dsot_core::catalog::CatalogProvider;
use dsot_core::config::StorageMode;
use dsot_core::files::AudioProbe;
use dsot_core::files::importer::{
    ImportMode, ImportOptions, ImportReport, ImportStatus, import_directory,
};
use dsot_core::model::{
    Artist, AudioAsset, InboxItem, InboxStatus, Recording, Release, ReleaseGroup, Track,
};
use lofty::tag::ItemKey::{AlbumTitle, TrackArtist, TrackNumber, TrackTitle};

const TITLES: &[&str] = &["Amazing Grace", "Canada"];

fn device() -> Device {
    let mut device = Device::new();
    device.config.storage.local.get_mut("music").unwrap().layout =
        "{artist}/{year} - {album}/{disc_prefix}{track:02} - {title}.{ext}".into();
    device
}

/// A folder outside of any volume with two files of "Trust".
fn album(device: &Device) -> PathBuf {
    let dir = device.dir.path().join("downloads/trust");
    audio::write_track(&dir.join("a.wav"), 1, "1", "amazing grace");
    audio::write_track(&dir.join("b.wav"), 2, "2", "canada");
    dir
}

fn options() -> ImportOptions {
    ImportOptions {
        target_volume: "music".into(),
        ..Default::default()
    }
}

fn trust() -> FakeCatalog {
    FakeCatalog::with([release(1, "Low", "Trust", &[TITLES])])
}

async fn try_import(
    device: &Device,
    dir: &Path,
    catalog: Option<&FakeCatalog>,
    options: &ImportOptions,
) -> dsot_core::Result<ImportReport> {
    let catalog = catalog.map(|catalog| catalog as &dyn CatalogProvider);
    import_directory(&device.storage(), dir, catalog, options).await
}

async fn import(
    device: &Device,
    dir: &Path,
    catalog: Option<&FakeCatalog>,
    options: &ImportOptions,
) -> ImportReport {
    let report = try_import(device, dir, catalog, options).await.unwrap();
    let errors: Vec<_> = report.imported.iter().flat_map(|a| &a.errors).collect();
    assert!(errors.is_empty() && report.errors.is_empty(), "{errors:?}");
    report
}

fn statuses(report: &ImportReport) -> Vec<ImportStatus> {
    let files = report.imported.iter().flat_map(|album| &album.files);
    files.map(|file| file.status).collect()
}

/// Every file below a folder with its content.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let entries = walkdir::WalkDir::new(root).into_iter().map(Result::unwrap);
    let files = entries.filter(|entry| entry.file_type().is_file());
    files
        .map(|f| (f.path().to_path_buf(), fs::read(f.path()).unwrap()))
        .collect()
}

#[tokio::test]
async fn a_matched_album_is_copied_and_cataloged() {
    let device = device();
    let dir = album(&device);
    let before = snapshot(&dir);
    let report = import(&device, &dir, Some(&trust()), &options()).await;
    assert_eq!(statuses(&report), [ImportStatus::Copied; 2]);
    assert_eq!(report.imported[0].external_id, Some(id(1)));
    assert!(report.imported[0].score.unwrap() > 0.99);
    let paths = [
        "Low/2002 - Trust/01 - Amazing Grace.wav",
        "Low/2002 - Trust/02 - Canada.wav",
    ];
    assert_eq!(device.paths("music"), paths);
    assert_eq!(snapshot(&dir), before);

    let release: Release = device.list().remove(0);
    assert_eq!(report.imported[0].release_id, Some(release.id));
    assert_eq!(release.mbid.unwrap().to_string(), id(1));
    let artist: Artist = device.list().remove(0);
    let recordings: Vec<Recording> = device.list();
    assert_eq!(recordings.len(), 2);
    assert!(recordings.iter().all(|r| r.artist_id == Some(artist.id)));
    assert_eq!(device.list::<Track>().len(), 2);
    let assets: Vec<AudioAsset> = device.list();
    for asset in &assets {
        assert!(asset.recording_id.is_some() && device.is_offered(asset));
        let copied = before
            .values()
            .any(|b| blake3::hash(b).to_string() == asset.blake3);
        assert!(copied, "content is unchanged");
    }

    // Neither a second import nor a scan finds anything new.
    let root = device.root();
    let report = import(&device, &dir, Some(&trust()), &options()).await;
    assert_eq!(statuses(&report), [ImportStatus::AlreadyPresent; 2]);
    assert_eq!(device.scan().unchanged, 2);
    assert_eq!((device.paths("music").len(), device.root()), (2, root));
}

#[tokio::test]
async fn tags_are_written_into_the_copies_only() {
    let mut device = device();
    let dir = album(&device);
    let before = snapshot(&dir);
    let options = ImportOptions {
        write_tags: true,
        ..options()
    };
    let report = import(&device, &dir, Some(&trust()), &options).await;
    assert_eq!(snapshot(&dir), before);
    let path = device.volume("music").join(&report.imported[0].files[0].to);
    let probe = AudioProbe::read(&path).unwrap();
    assert_eq!(probe.tags.title.as_deref(), Some("Amazing Grace"));
    assert_eq!(probe.tags.release_mbid.unwrap().to_string(), id(1));
    let assets: Vec<AudioAsset> = device.list();
    assert_eq!(assets.len(), 2, "originals are not in the library");
    assert!(
        assets
            .iter()
            .any(|asset| asset.blake3 == probe.asset.blake3)
    );
    let report = import(&device, &dir, Some(&trust()), &options).await;
    assert_eq!(statuses(&report), [ImportStatus::AlreadyPresent; 2]);

    device.add_volume("other", StorageMode::Managed).no_metadata = true;
    let options = ImportOptions {
        target_volume: "other".into(),
        ..options
    };
    let error = try_import(&device, &dir, Some(&trust()), &options).await;
    assert!(matches!(error, Err(DsotError::StorageNoMetadata(name)) if name == "other"));
    assert!(snapshot(&device.volume("other")).is_empty());
}

#[tokio::test]
async fn moving_deletes_only_what_was_imported() {
    let device = device();
    let dir = album(&device);
    let originals = snapshot(&dir);
    let restore = || {
        fs::create_dir_all(&dir).unwrap();
        for (path, content) in &originals {
            fs::write(path, content).unwrap();
        }
    };
    let downloads = dir.parent().unwrap().to_path_buf();
    fs::write(downloads.join("trust/cover.jpg"), "image").unwrap();
    let single = downloads.join("single/x.wav");
    audio::write(&single, &audio::wav(9), &[(AlbumTitle, "Unknown")]);
    let options = ImportOptions {
        mode: ImportMode::Move,
        ..options()
    };
    let report = import(&device, &downloads, Some(&trust()), &options).await;
    assert_eq!((report.imported.len(), report.inbox.len()), (1, 1));
    assert!(report.imported[0].files.iter().all(|f| f.source_removed));
    let left: Vec<_> = snapshot(&downloads).into_keys().collect();
    assert_eq!(left, [single, downloads.join("trust/cover.jpg")]);

    // A file that is there already is deleted, too, and its empty folder.
    fs::remove_file(downloads.join("trust/cover.jpg")).unwrap();
    restore();
    let report = import(&device, &downloads, Some(&trust()), &options).await;
    assert_eq!(statuses(&report), [ImportStatus::AlreadyPresent; 2]);
    assert!(!downloads.join("trust").exists());
    assert_eq!(device.paths("music").len(), 2);

    // Unless the copy got damaged since.
    restore();
    let copy = device.volume("music").join(&device.paths("music")[0]);
    let mut damaged = fs::read(&copy).unwrap();
    let modified = fs::metadata(&copy).unwrap().modified().unwrap();
    damaged[60] ^= 1;
    fs::write(&copy, damaged).unwrap();
    let file = fs::File::options().write(true).open(&copy).unwrap();
    file.set_modified(modified).unwrap();
    let report = try_import(&device, &dir, Some(&trust()), &options).await;
    assert_eq!(report.unwrap().imported[0].errors.len(), 1);
    assert!(dir.join("a.wav").exists() && !dir.join("b.wav").exists());
}

#[tokio::test]
async fn a_failed_copy_keeps_the_original() {
    let device = device();
    let dir = album(&device);
    // A file where the folder of the album should be.
    fs::write(device.volume("music").join("Low"), "in the way").unwrap();
    let options = ImportOptions {
        mode: ImportMode::Move,
        ..options()
    };
    let before = snapshot(&dir);
    let report = try_import(&device, &dir, Some(&trust()), &options).await;
    assert_eq!(report.unwrap().imported[0].errors.len(), 2);
    assert_eq!(snapshot(&dir), before);
    assert!(device.paths("music").is_empty());
}

#[tokio::test]
async fn a_dry_run_changes_nothing() {
    let device = device();
    let downloads = album(&device).parent().unwrap().to_path_buf();
    audio::write(&downloads.join("x/x.wav"), &audio::wav(9), &[]);
    let before = (snapshot(&downloads), device.root());
    for as_is in [false, true] {
        let options = ImportOptions {
            mode: ImportMode::Move,
            dry_run: true,
            as_is,
            ..options()
        };
        let report = import(&device, &downloads, Some(&trust()), &options).await;
        assert_eq!(report.inbox.len(), usize::from(!as_is));
        let to = &report.imported[0].files[1].to;
        let expected = if as_is {
            "Low/0000 - Trust/02 - canada.wav"
        } else {
            "Low/2002 - Trust/02 - Canada.wav"
        };
        assert_eq!(to, expected);
        assert!(
            statuses(&report)
                .iter()
                .all(|s| *s == ImportStatus::Planned)
        );
    }
    assert_eq!((snapshot(&downloads), device.root()), before);
    assert!(snapshot(&device.volume("music")).is_empty());
}

#[tokio::test]
async fn doubtful_albums_wait_in_the_inbox_until_resolved() {
    let device = device();
    let dir = album(&device);
    let before = snapshot(&dir);
    let twins = twins("Low", "Trust", TITLES);
    let mut broken = trust();
    broken.broken = Some(503);
    for (catalog, reason) in [
        (&FakeCatalog::default(), "no release found"),
        (&broken, "HTTP 503"),
        (&twins, "equally well"),
        (&twins, "equally well"),
    ] {
        let report = import(&device, &dir, Some(catalog), &options()).await;
        assert!(report.imported.is_empty());
        assert!(report.inbox[0].reason.contains(reason));
        let items: Vec<InboxItem> = device.list();
        assert_eq!(items.len(), 1, "one entry, kept up to date");
        assert_eq!(items[0].status, InboxStatus::Pending);
        assert!(items[0].content.contains(reason), "{}", items[0].content);
        assert!(items[0].content.contains(dir.to_str().unwrap()));
    }
    assert!(device.list::<InboxItem>()[0].content.contains(&id(2)));
    assert_eq!(snapshot(&dir), before);
    assert!(device.list::<Artist>().is_empty());

    let options = ImportOptions {
        explicit_release_id: Some(id(2)),
        ..options()
    };
    let report = import(&device, &dir, Some(&twins), &options).await;
    assert_eq!(report.imported[0].external_id, Some(id(2)));
    let item: InboxItem = device.list().remove(0);
    let release: Release = device.list().remove(0);
    assert_eq!(item.status, InboxStatus::Resolved);
    assert_eq!(item.resolved_id, Some(release.id));
}

#[tokio::test]
async fn a_named_release_must_fit_the_files() {
    let device = device();
    let downloads = album(&device).parent().unwrap().to_path_buf();
    let catalog = FakeCatalog::with([
        release(1, "Low", "Trust", &[TITLES]),
        release(2, "Low", "Single", &[&["Canada"]]),
    ]);
    let named = |n| ImportOptions {
        explicit_release_id: Some(id(n)),
        ..options()
    };
    let error = try_import(&device, &downloads, Some(&catalog), &named(2)).await;
    assert!(matches!(error, Err(DsotError::Import(_))), "{error:?}");
    for title in ["Two-Step", "Immune"] {
        let tags = [(TrackTitle, title), (TrackArtist, "X"), (AlbumTitle, "Y")];
        let path = downloads.join("other").join(title).with_extension("wav");
        audio::write(&path, &audio::wav(u16::from(title.as_bytes()[0])), &tags);
    }
    let error = try_import(&device, &downloads, Some(&catalog), &named(1)).await;
    assert!(matches!(error, Err(DsotError::Import(e)) if e.contains("2 albums")));
    let error = try_import(&device, &downloads, None, &named(1)).await;
    assert!(matches!(error, Err(DsotError::Import(_))));
    assert!(device.list::<Release>().is_empty() && device.paths("music").is_empty());
}

#[tokio::test]
async fn tags_are_enough_as_is() {
    let device = device();
    let dir = device.dir.path().join("downloads");
    let single = [(TrackTitle, "Venus"), (TrackArtist, "Low")];
    audio::write(&dir.join("venus.wav"), &audio::wav(1), &single);
    audio::write(&dir.join("untagged/noise.wav"), &audio::wav(2), &[]);
    for (n, artist) in [(3, "A"), (4, "B")] {
        let tags = [
            (TrackTitle, "Song"),
            (TrackArtist, artist),
            (AlbumTitle, "Hits"),
            (TrackNumber, if n == 3 { "1" } else { "2" }),
        ];
        audio::write(&dir.join(format!("hits/{n}.wav")), &audio::wav(n), &tags);
    }
    let options = ImportOptions {
        as_is: true,
        ..options()
    };
    let catalog = trust();
    let report = import(&device, &dir, Some(&catalog), &options).await;
    assert_eq!((report.imported.len(), catalog.requests()), (3, 0));
    let paths = device.paths("music");
    assert_eq!(paths.len(), 4);
    assert!(paths.contains(&"Various Artists/0000 - Hits/02 - Song.wav".to_string()));
    assert!(
        paths.iter().any(|path| path.ends_with("noise.wav")),
        "{paths:?}"
    );
    let group: ReleaseGroup = device.list().remove(0);
    let artists: Vec<Artist> = device.list();
    assert!(artists.iter().all(|a| a.name != "A"), "{artists:?}");
    let named = |name: &str| artists.iter().find(|a| a.name == name).unwrap().id;
    assert_eq!(group.artist_id, named("Various Artists"));
    let recordings: Vec<Recording> = device.list();
    let venus = recordings.iter().find(|r| r.title == "Venus").unwrap();
    assert_eq!(venus.artist_id, Some(named("Low")));
    let assets = device.with(|s| s.library().assets_of_artist(named("Low")));
    assert_eq!(assets.len(), 1);

    // The dry run names the same places.
    let copy = Device::new();
    let dry = ImportOptions {
        dry_run: true,
        ..options
    };
    let mut other = copy;
    other.config.storage.local.get_mut("music").unwrap().layout =
        device.config.storage.local["music"].layout.clone();
    let report = import(&other, &dir, None, &dry).await;
    let files = report.imported.iter().flat_map(|a| &a.files);
    let mut planned: Vec<_> = files.map(|f| f.to.clone()).collect();
    planned.sort();
    assert_eq!(planned, paths);
}

#[tokio::test]
async fn volumes_are_protected() {
    let mut device = device();
    device.add_volume("archive", StorageMode::ReadOnly);
    audio::write_track(
        &device.volume("archive").join("a.wav"),
        1,
        "1",
        "Amazing Grace",
    );
    audio::write_track(&device.volume("archive").join("b.wav"), 2, "2", "Canada");
    device.scan();
    let moving = ImportOptions {
        mode: ImportMode::Move,
        ..options()
    };
    let archive = device.volume("archive");
    for dir in [archive.as_path(), device.dir.path()] {
        let error = try_import(&device, dir, Some(&trust()), &moving).await;
        assert!(matches!(error, Err(DsotError::StorageReadOnly(name)) if name == "archive"));
    }
    let into = ImportOptions {
        target_volume: "archive".into(),
        ..options()
    };
    let dir = album(&device);
    let error = try_import(&device, &dir, Some(&trust()), &into).await;
    assert!(matches!(error, Err(DsotError::StorageReadOnly(_))));

    let report = import(&device, &archive, Some(&trust()), &options()).await;
    assert_eq!(statuses(&report), [ImportStatus::Copied; 2]);
    assert_eq!(device.paths("archive").len(), 2);
    let inside = device.volume("music").join("Low");
    let error = try_import(&device, &inside, Some(&trust()), &options()).await;
    assert!(matches!(error, Err(DsotError::Import(_))));

    fs::remove_dir_all(device.volume("music")).unwrap();
    let error = try_import(&device, &dir, Some(&trust()), &options()).await;
    assert!(
        matches!(error, Err(DsotError::StorageUnavailable { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn moving_between_volumes_updates_both() {
    let mut device = device();
    device.add_volume("old", StorageMode::Managed);
    let old = device.volume("old");
    audio::write_track(&old.join("a.wav"), 1, "1", "Amazing Grace");
    audio::write_track(&old.join("b.wav"), 2, "2", "Canada");
    device.scan();
    let moving = ImportOptions {
        mode: ImportMode::Move,
        ..options()
    };
    import(&device, &old, Some(&trust()), &moving).await;
    assert_eq!(
        (device.paths("old").len(), device.paths("music").len()),
        (0, 2)
    );
    let assets: Vec<AudioAsset> = device.list();
    assert_eq!(assets.len(), 2);
    assert!(assets.iter().all(|asset| device.is_offered(asset)));
    assert_eq!(device.list::<Recording>().len(), 2);
}

#[tokio::test]
async fn album_tracks_know_their_artist_but_not_their_guests() {
    let device = device();
    let dir = album(&device);
    let guest = [
        (TrackTitle, "Candy Girl"),
        (TrackArtist, "Low feat. Someone"),
        (AlbumTitle, "Trust"),
        (TrackNumber, "3"),
    ];
    audio::write(&dir.join("c.wav"), &audio::wav(3), &guest);
    import(&device, &dir, None, &options()).await;
    let low: Artist = device.list().remove(0);
    assert_eq!(device.list::<Artist>().len(), 1);
    for recording in device.list::<Recording>() {
        let expected = (recording.title != "Candy Girl").then_some(low.id);
        assert_eq!(recording.artist_id, expected, "{}", recording.title);
    }
}
