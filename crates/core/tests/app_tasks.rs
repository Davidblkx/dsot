//! Watching and cancelling long work, on this machine only.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::audio;
use common::catalog::{FakeCatalog, chain, twins};
use dsot_core::DsotError;
use dsot_core::app::*;
use dsot_core::catalog::ProviderChain;
use dsot_core::config::ConfigLoadOptions;
use dsot_core::model::Artist;
use serde_json::json;
use tempfile::TempDir;

struct Device {
    dir: TempDir,
    app: App,
}

impl Device {
    fn offline(name: &str, catalogs: ProviderChain) -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("music")).unwrap();
        let config = dir.path().join("config.toml");
        let text = format!(
            "data_dir = '{0}/data'\n[device]\nname = \"{name}\"\n[network]\n\
             relay_enabled = false\nauto_sync_on_start = false\nauto_sync_interval_secs = 0\n\
             auto_sync_debounce_secs = 0\n[storage.local.default]\npath = '{0}/music'\n",
            dir.path().display()
        );
        fs::write(&config, text).unwrap();
        let sources = ConfigLoadOptions {
            os_config_path: Some(config),
            ..Default::default()
        };
        let app = App::open_with_catalogs(sources, catalogs).unwrap();
        Self { dir, app }
    }

    async fn start(name: &str) -> Self {
        let device = Self::offline(name, chain(&[]));
        device.app.start_network().await.unwrap();
        device
    }

    async fn join(&self, host: &Self) {
        let ticket = host.app.invite().await.unwrap();
        let report = self.app.pair(&ticket, false).await.unwrap();
        assert_eq!(report.sync.error, None);
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn write_tracks(&self, folder: &str, seeds: std::ops::Range<u16>) {
        fs::create_dir_all(self.path(folder)).unwrap();
        for seed in seeds {
            let path = self.path(folder).join(format!("{seed}.wav"));
            audio::write_track(&path, seed, &seed.to_string(), &format!("Song {seed}"));
        }
    }

    fn task(&self, kind: TaskKind) -> Option<TaskInfo> {
        self.app.tasks().into_iter().find(|task| task.kind == kind)
    }

    async fn sync_with(&self, other: &Self) {
        let addr = other.app.start_network().await.unwrap().addr();
        let node = self.app.start_network().await.unwrap();
        node.sync_with(addr).await.unwrap();
    }
}

async fn eventually(what: &str, check: impl AsyncFn() -> bool) {
    for _ in 0..2000 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("never happened: {what}");
}

#[tokio::test(flavor = "multi_thread")]
async fn scans_can_be_watched_and_cancelled() {
    let device = Device::offline("nas", chain(&[]));
    device.write_tracks("music", 0..3);
    device.app.scan(ScanRequest::default()).await.unwrap();
    let task = device.task(TaskKind::Scan).unwrap();
    assert_eq!((task.completed, task.total), (3, Some(3)));
    assert_eq!(task.status, TaskStatus::Completed);
    assert_eq!(task.title, "Scan all storages");
    assert_eq!(task.detail.as_deref(), Some("default — 3 added"));

    // Cancelled before all of these many files are done. One that is known
    // and gone by now must not be forgotten without having looked.
    device.write_tracks("music", 3..300);
    fs::remove_file(device.path("music/0.wav")).unwrap();
    let scan = tokio::spawn({
        let app = device.app.clone();
        async move { app.scan(ScanRequest::default()).await.unwrap() }
    });
    eventually("it is in the middle", async || {
        let task = device.task(TaskKind::Scan).unwrap();
        task.status == TaskStatus::Running && task.completed > 2
    })
    .await;
    let running = device.task(TaskKind::Scan).unwrap();
    assert!(device.app.cancel_task(running.id));
    let report = scan.await.unwrap();
    assert!(report.stopped && report.volumes_scanned.is_empty());
    assert_eq!(report.pruned, 0);
    let task = device.task(TaskKind::Scan).unwrap();
    assert_eq!((task.id, task.status), (running.id, TaskStatus::Cancelled));
    assert!(task.completed < task.total.unwrap(), "{task:?}");
    assert!(!device.app.cancel_task(running.id));

    let report = device.app.scan(ScanRequest::default()).await.unwrap();
    assert_eq!((report.stopped, report.pruned), (false, 1));
    assert_eq!(device.app.clear_finished_tasks(), 3);
    assert_eq!(device.app.tasks(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn imports_and_organizing_are_tasks_too() {
    let album = twins("Low", "Trust", &["Song 0", "Song 1"]);
    let device = Device::offline("nas", chain(&[&album]));
    device.write_tracks("downloads", 0..2);
    let import = ImportRequest {
        path: device.path("downloads"),
        as_is: true,
        ..Default::default()
    };
    device.app.import_directory(import).await.unwrap();
    let task = device.task(TaskKind::Import).unwrap();
    assert_eq!((task.completed, task.total), (1, Some(1)));
    assert_eq!(
        (task.title.as_str(), task.unit.as_str()),
        ("Import downloads", "albums")
    );
    assert_eq!(task.detail.as_deref(), Some("1 imported, 0 in the inbox"));

    let organize = |dry_run, volume: &str| {
        device.app.organize(OrganizeRequest {
            dry_run,
            volume: volume.into(),
            write_tags: true,
        })
    };
    organize(true, "default").await.unwrap();
    assert!(device.task(TaskKind::Organize).is_none(), "only a preview");
    organize(false, "default").await.unwrap();
    let task = device.task(TaskKind::Organize).unwrap();
    assert_eq!((task.completed, task.total), (2, Some(2)));
    organize(false, "bogus").await.unwrap_err();
    let task = device.task(TaskKind::Organize).unwrap();
    assert_eq!(task.status, TaskStatus::Failed);
    assert!(task.error.unwrap().contains("bogus"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_import_leaves_the_other_albums_alone() {
    let broken = FakeCatalog {
        slow: Some(Duration::from_secs(60)),
        ..Default::default()
    };
    let device = Device::offline("nas", chain(&[&broken]));
    device.write_tracks("downloads", 0..2);
    let import = |app: App, path| async move {
        let request = ImportRequest {
            path,
            ..Default::default()
        };
        app.import_directory(request).await
    };
    let path = device.path("downloads");
    let first = tokio::spawn(import(device.app.clone(), path.clone()));
    eventually("the first one asks", async || {
        let task = device.task(TaskKind::Import);
        task.is_some_and(|task| task.detail.as_deref() == Some("Trust"))
    })
    .await;
    // The second one waits for the first, and can be cancelled meanwhile.
    let second = tokio::spawn(import(device.app.clone(), path));
    eventually("the second one waits", async || {
        let tasks = device.app.tasks();
        tasks.len() == 2 && tasks[0].detail.as_deref() == Some("waiting for other work")
    })
    .await;
    let tasks = device.app.tasks();
    assert!(device.app.cancel_task(tasks[0].id));
    let error = second.await.unwrap().unwrap_err();
    assert!(matches!(error, DsotError::Aborted(_)));
    assert!(device.app.cancel_task(tasks[1].id));
    let report = first.await.unwrap().unwrap();
    assert!(report.stopped && report.imported.is_empty() && report.inbox.is_empty());
    assert_eq!(device.app.inbox(None).await.unwrap(), []);
    let tasks = device.app.tasks();
    assert!(tasks.iter().all(|t| t.status == TaskStatus::Cancelled));
}

#[tokio::test(flavor = "multi_thread")]
async fn syncs_tell_what_was_exchanged() {
    let (x, y) = (Device::start("x").await, Device::start("y").await);
    let input = ArtistInput {
        name: "Low".into(),
        ..Default::default()
    };
    x.app.create_artist(input).await.unwrap();
    y.join(&x).await;
    assert_eq!(y.app.list::<Artist>().await.unwrap().len(), 1);
    let task = y.task(TaskKind::Sync).unwrap();
    assert_eq!(
        (task.title.as_str(), task.status),
        ("Sync with x", TaskStatus::Completed)
    );
    assert_eq!((task.completed, task.total), (1, Some(1)));
    let detail = task.detail.unwrap();
    assert!(detail.starts_with("1 of 1 devices reached"), "{detail}");

    x.app.stop_network().await.unwrap();
    let report = y.app.sync_network().await.unwrap();
    assert_eq!((report.peers_unreachable, report.stopped), (1, false));
    let task = y.task(TaskKind::Sync).unwrap();
    assert_eq!((task.status, task.completed), (TaskStatus::Failed, 1));
    assert!(task.error.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sync_with_a_silent_device_can_be_cancelled() {
    let (x, y) = (Device::start("x").await, Device::start("y").await);
    y.join(&x).await;
    x.app.stop_network().await.unwrap();
    let sync = tokio::spawn({
        let app = y.app.clone();
        async move { app.sync(None).await }
    });
    let running = async || {
        let task = y.task(TaskKind::Sync).unwrap();
        task.status == TaskStatus::Running
    };
    eventually("it started", running).await;
    assert!(y.app.cancel_task(y.app.tasks()[0].id));
    let report = tokio::time::timeout(Duration::from_secs(2), sync).await;
    assert!(report.unwrap().unwrap().unwrap().stopped);
    assert_eq!(y.app.tasks()[0].status, TaskStatus::Cancelled);
}

#[tokio::test(flavor = "multi_thread")]
async fn mirroring_can_be_watched_and_cancelled() {
    let (laptop, nas) = (Device::start("laptop").await, Device::start("nas").await);
    nas.join(&laptop).await;
    laptop.write_tracks("music", 0..2);
    laptop.app.scan(ScanRequest::default()).await.unwrap();
    laptop.sync_with(&nas).await;
    let limit = async |bytes: u64| {
        let patch = json!({ "storage": { "mirror_max_bytes_per_sec": bytes } });
        let patch = serde_json::from_value(patch).unwrap();
        nas.app.patch_config(patch).await.unwrap();
    };
    limit(10).await; // so slow that nothing gets through
    let sweep = tokio::spawn({
        let app = nas.app.clone();
        async move { app.mirror_now(Some("default".into())).await.unwrap() }
    });
    eventually("it started", async || {
        let task = nas.task(TaskKind::Mirror);
        task.is_some_and(|task| task.total == Some(2) && task.detail.is_some())
    })
    .await;
    let task = nas.task(TaskKind::Mirror).unwrap();
    assert_eq!(
        (task.title.as_str(), task.completed),
        ("Mirror to default", 0)
    );
    assert!(nas.app.cancel_task(task.id));
    let report = tokio::time::timeout(Duration::from_secs(5), sweep).await;
    assert!(report.unwrap().unwrap().stopped);
    let task = nas.task(TaskKind::Mirror).unwrap();
    assert_eq!(task.status, TaskStatus::Cancelled);
    assert!(!nas.app.mirror_status().await.unwrap().active);

    limit(0).await;
    let report = nas.app.mirror_now(Some("default".into())).await.unwrap();
    assert_eq!(report.completed, 2);
    let task = nas.task(TaskKind::Mirror).unwrap();
    assert_eq!((task.completed, task.total), (2, Some(2)));
    assert_eq!(task.bytes_transferred, Some(report.bytes_transferred));

    // In the background it only shows up if something is missing.
    let patch = json!({ "storage": { "local": { "default": { "auto_mirror": true } } } });
    let patch = serde_json::from_value(patch).unwrap();
    nas.app.clear_finished_tasks();
    nas.app.patch_config(patch).await.unwrap();
    laptop.write_tracks("music", 2..3);
    laptop.app.scan(ScanRequest::default()).await.unwrap();
    laptop.sync_with(&nas).await;
    eventually("the new file is mirrored", async || {
        let task = nas.task(TaskKind::Mirror);
        task.is_some_and(|task| task.status == TaskStatus::Completed && task.completed == 1)
    })
    .await;
    let tasks = nas.app.tasks();
    let mirrors = tasks.iter().filter(|t| t.kind == TaskKind::Mirror);
    assert_eq!(mirrors.count(), 1);
}
