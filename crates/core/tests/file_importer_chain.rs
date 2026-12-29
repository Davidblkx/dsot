//! Importing with several catalogs.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::path::{Path, PathBuf};

use common::catalog::{FakeCatalog, chain, id, release};
use common::{Device, audio};
use dsot_core::catalog::{CatalogRelease, ProviderChain};
use dsot_core::files::importer::{ImportOptions, ImportReport, import_directory};
use dsot_core::model::{ExternalId, InboxItem, InboxStatus, Release};
use dsot_core::{DsotError, Result};
use lofty::tag::ItemKey::{AlbumTitle, MusicBrainzReleaseId, TrackArtist, TrackNumber, TrackTitle};

const TITLES: &[&str] = &["Amazing Grace", "Canada"];

/// Two files of "Trust", which may name a MusicBrainz release.
fn album(device: &Device, mbid: Option<&str>) -> PathBuf {
    let dir = device.dir.path().join("trust");
    for (n, title) in (1..).zip(TITLES) {
        let number = n.to_string();
        let mut tags = vec![
            (TrackTitle, *title),
            (TrackArtist, "Low"),
            (AlbumTitle, "Trust"),
            (TrackNumber, number.as_str()),
        ];
        tags.extend(mbid.map(|mbid| (MusicBrainzReleaseId, mbid)));
        audio::write(&dir.join(format!("{n}.wav")), &audio::wav(n), &tags);
    }
    dir
}

/// A release as catalogs without MBIDs have it.
fn foreign(external_id: &str, titles: &[&str]) -> CatalogRelease {
    CatalogRelease {
        external_id: external_id.into(),
        mbid: None,
        ..release(1, "Low", "Trust", &[titles])
    }
}

fn catalog(name: &'static str, releases: Vec<CatalogRelease>) -> FakeCatalog {
    FakeCatalog {
        name,
        ..FakeCatalog::with(releases)
    }
}

fn broken(name: &'static str) -> FakeCatalog {
    FakeCatalog {
        broken: Some(509),
        ..catalog(name, vec![foreign("1", TITLES)])
    }
}

fn options() -> ImportOptions {
    ImportOptions {
        target_volume: "music".into(),
        ..Default::default()
    }
}

fn named(reference: &str) -> ImportOptions {
    ImportOptions {
        explicit_release_id: Some(reference.into()),
        ..options()
    }
}

async fn import(
    device: &Device,
    dir: &Path,
    chain: &ProviderChain,
    options: &ImportOptions,
) -> Result<ImportReport> {
    import_directory(&device.storage(), dir, Some(chain), options).await
}

#[tokio::test]
async fn the_first_catalog_with_a_match_wins() {
    let good = || catalog("discogs", vec![foreign("249504", TITLES)]);
    let miss = || {
        catalog(
            "deezer",
            vec![foreign("7", &["Some", "Other", "Songs", "Here"])],
        )
    };
    for first in [broken("deezer"), miss(), catalog("deezer", vec![])] {
        let device = Device::new();
        let dir = album(&device, None);
        let (second, last) = (good(), catalog("musicbrainz", vec![]));
        let chain = chain(&[&first, &second, &last]);
        let report = import(&device, &dir, &chain, &options()).await.unwrap();
        assert!(report.inbox.is_empty());
        let imported = &report.imported[0];
        assert_eq!(imported.provider.as_deref(), Some("discogs"));
        assert_eq!(imported.external_id.as_deref(), Some("249504"));
        assert_eq!((imported.files.len(), last.requests()), (2, 0));
        let ids: Vec<ExternalId> = device.list();
        assert_eq!(ids.len(), 1);
        assert_eq!(
            (ids[0].provider.as_str(), ids[0].external_id.as_str()),
            ("discogs", "249504")
        );
        assert_eq!(Some(ids[0].entity_id), imported.release_id);
    }
}

#[tokio::test]
async fn a_musicbrainz_id_in_the_files_goes_first() {
    let device = Device::new();
    let dir = album(&device, Some(&id(2)));
    let deezer = catalog("deezer", vec![foreign("7", TITLES)]);
    let musicbrainz = catalog("musicbrainz", vec![release(2, "Low", "Trust", &[TITLES])]);
    let both = chain(&[&deezer, &musicbrainz]);
    let report = import(&device, &dir, &both, &options()).await.unwrap();
    assert_eq!(report.imported[0].provider.as_deref(), Some("musicbrainz"));
    assert_eq!((deezer.requests(), musicbrainz.requests()), (0, 1));

    // Without MusicBrainz, or if it is down, the id does not matter.
    let device = Device::new();
    let dir = album(&device, Some(&id(2)));
    let down = broken("musicbrainz");
    for chain in [chain(&[&deezer]), chain(&[&down, &deezer])] {
        let report = import(&device, &dir, &chain, &options()).await.unwrap();
        assert_eq!(report.imported[0].provider.as_deref(), Some("deezer"));
    }
}

#[tokio::test]
async fn the_inbox_suggests_releases_of_every_catalog() {
    let device = Device::new();
    let dir = album(&device, None);
    let long = ["Amazing Grace", "Canada", "3", "4"];
    let deezer = catalog("deezer", vec![foreign("302127", &long)]);
    let discogs = catalog("discogs", vec![foreign("249504", &["X", "Y", "Z", "W"])]);
    let all = chain(&[&deezer, &broken("musicbrainz"), &discogs]);
    let report = import(&device, &dir, &all, &options()).await.unwrap();
    let suggestions = report.inbox[0].suggestions.iter();
    let suggestions: Vec<_> = suggestions.map(|s| s.reference()).collect();
    assert_eq!(suggestions, ["deezer:302127", "discogs:249504"]);
    let item = device.list::<InboxItem>().remove(0);
    let hint = "suggested releases: deezer:302127, discogs:249504;";
    assert!(item.content.contains(hint), "{}", item.content);

    let report = import(&device, &dir, &all, &named("deezer:302127")).await;
    let report = report.unwrap();
    assert_eq!(report.imported[0].provider.as_deref(), Some("deezer"));
    let item = device.list::<InboxItem>().remove(0);
    let release = device.list::<Release>().remove(0);
    assert_eq!(item.status, InboxStatus::Resolved);
    assert_eq!(item.resolved_id, Some(release.id));
}

#[tokio::test]
async fn an_error_is_reported_when_nothing_was_found() {
    let device = Device::new();
    let dir = album(&device, None);
    let chain = chain(&[&broken("deezer"), &catalog("discogs", vec![])]);
    let report = import(&device, &dir, &chain, &options()).await.unwrap();
    let reason = &report.inbox[0].reason;
    assert!(reason.contains("HTTP 509"), "{reason}");
}

#[tokio::test]
async fn catalogs_and_releases_can_be_named() {
    let device = Device::new();
    let dir = album(&device, None);
    let deezer = catalog("deezer", vec![foreign("7", TITLES)]);
    let discogs = catalog("discogs", vec![foreign("8", TITLES)]);
    let both = chain(&[&deezer, &discogs]);
    let only = |provider: &str, release: Option<&str>| ImportOptions {
        provider: Some(provider.into()),
        explicit_release_id: release.map(Into::into),
        dry_run: true,
        ..options()
    };
    for (options, id) in [
        (only("discogs", None), "8"),
        (only("discogs", Some("8")), "8"),
        (only("Discogs", Some("discogs:8")), "8"),
        (only("deezer", Some("7")), "7"),
    ] {
        let report = import(&device, &dir, &both, &options).await.unwrap();
        assert_eq!(report.imported[0].external_id.as_deref(), Some(id));
    }
    for options in [
        only("bogus", None),
        only("deezer", Some("discogs:8")),
        only("deezer", Some("9")),
        named("8"),
        named("bogus:8"),
        named(&id(1)),
    ] {
        let result = import(&device, &dir, &both, &options).await;
        assert!(result.is_err(), "{options:?}");
    }
    let none = import(&device, &dir, &chain(&[]), &options()).await;
    assert!(matches!(none, Err(DsotError::Import(e)) if e.contains("no catalog")));
}
