//! Applications that mirror the files of each other, on this machine only.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::audio;
use dsot_core::DsotError;
use dsot_core::app::*;
use dsot_core::config::ConfigLoadOptions;
use serde_json::{Value, json};
use tempfile::TempDir;

struct Device {
    dir: TempDir,
    app: App,
}

impl Device {
    /// Only syncs when told to.
    async fn start(name: &str) -> Self {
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
        let app = App::open(ConfigLoadOptions {
            os_config_path: Some(config),
            ..Default::default()
        });
        let app = app.unwrap();
        app.start_network().await.unwrap();
        Self { dir, app }
    }

    async fn join(&self, host: &Self) {
        let ticket = host.app.invite().await.unwrap();
        let report = self.app.pair(&ticket, false).await.unwrap();
        assert_eq!(report.sync.error, None);
    }

    fn music(&self) -> PathBuf {
        self.dir.path().join("music")
    }

    async fn add_track(&self, seed: u16, title: &str) {
        let path = self.music().join(format!("{seed}.wav"));
        audio::write_track(&path, seed, &seed.to_string(), title);
        let report = self.app.scan(ScanRequest::default()).await.unwrap();
        assert_eq!(report.added, 1);
    }

    async fn patch_storage(&self, storage: Value) -> ConfigChange {
        let patch = json!({ "storage": storage });
        let patch = serde_json::from_value(patch).unwrap();
        self.app.patch_config(patch).await.unwrap()
    }

    async fn auto_mirror(&self, on: bool) {
        let patch = json!({ "local": { "default": { "auto_mirror": on } } });
        assert!(!self.patch_storage(patch).await.restart_required);
    }

    /// Sync with a device at its current address, as there is no lookup.
    async fn sync_with(&self, other: &Self) {
        let addr = other.app.start_network().await.unwrap().addr();
        let node = self.app.start_network().await.unwrap();
        node.sync_with(addr).await.unwrap();
    }

    fn mirrored(&self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.music().join("Low/Trust").join(name)).ok()
    }

    async fn status(&self) -> MirrorStatus {
        self.app.mirror_status().await.unwrap()
    }
}

/// Wait for something that happens in the background.
async fn eventually(what: &str, check: impl AsyncFn() -> bool) {
    for _ in 0..200 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("never happened: {what}");
}

#[tokio::test(flavor = "multi_thread")]
async fn new_files_are_mirrored_after_every_sync() {
    let (laptop, nas) = (Device::start("laptop").await, Device::start("nas").await);
    nas.auto_mirror(true).await;
    nas.join(&laptop).await;
    laptop.add_track(1, "Canada").await;
    laptop.add_track(2, "Tonight").await;
    laptop.sync_with(&nas).await;
    eventually("both are there", async || {
        let status = nas.status().await;
        status.pending == 0 && status.completed == 2 && !status.active
    })
    .await;
    let original = fs::read(laptop.music().join("1.wav")).unwrap();
    assert_eq!(nas.mirrored("1-01 - Canada.wav").unwrap(), original);
    let status = nas.status().await;
    assert_eq!(status.enabled_volumes, ["default"]);
    assert!(status.failed_peers.is_empty() && status.errors.is_empty());
    assert_eq!(nas.app.cache_status().await.unwrap().files, 0);

    // A run without anything to do does not hide what was copied before.
    assert_eq!(nas.app.mirror_now(None).await.unwrap().completed, 0);
    assert_eq!(nas.status().await.completed, 2);

    laptop.add_track(3, "Time Is").await;
    laptop.sync_with(&nas).await;
    eventually("the third one follows", async || {
        nas.mirrored("1-03 - Time Is.wav").is_some()
    })
    .await;
    assert!(laptop.status().await.enabled_volumes.is_empty());
    assert_eq!(fs::read_dir(laptop.music()).unwrap().count(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn mirroring_continues_when_a_device_is_back() {
    let (laptop, nas) = (Device::start("laptop").await, Device::start("nas").await);
    nas.join(&laptop).await;
    laptop.add_track(1, "Canada").await;
    laptop.sync_with(&nas).await;
    laptop.app.stop_network().await.unwrap();

    // Turning it on is enough to start.
    nas.auto_mirror(true).await;
    eventually("the laptop is missed", async || {
        let status = nas.status().await;
        status.failed_peers == ["laptop"] && !status.active
    })
    .await;
    let status = nas.status().await;
    assert_eq!((status.completed, status.pending), (0, 1));
    assert!(nas.mirrored("1-01 - Canada.wav").is_none());

    laptop.sync_with(&nas).await;
    eventually("the file is there", async || {
        nas.mirrored("1-01 - Canada.wav").is_some()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sweep_can_be_asked_for_and_stopped() {
    let device = Device::start("nas").await;
    let error = device.app.mirror_now(None).await.unwrap_err();
    assert!(matches!(error, DsotError::InvalidInput(_)), "{error}");
    let error = device.app.mirror_now(Some("usb".into())).await;
    assert!(matches!(error, Err(DsotError::BackendNotConfigured(_))));

    // So slow that the second file never gets through.
    let nas = Device::start("other").await;
    nas.join(&device).await;
    device.add_track(1, "Canada").await;
    device.add_track(2, "Tonight").await;
    device.sync_with(&nas).await;
    let slow = json!({ "mirror_max_bytes_per_sec": 10 });
    assert!(!nas.patch_storage(slow).await.restart_required);
    let sweep = tokio::spawn({
        let app = nas.app.clone();
        async move { app.mirror_now(Some("default".into())).await.unwrap() }
    });
    eventually("it started", async || {
        let status = nas.status().await;
        status.active && status.current_volume.as_deref() == Some("default")
    })
    .await;
    nas.patch_storage(json!({ "mirror_max_bytes_per_sec": 0 }))
        .await;
    assert!(sweep.await.unwrap().stopped);
    assert!(!nas.status().await.active);

    let report = nas.app.mirror_now(Some("default".into())).await.unwrap();
    assert!(!report.stopped && report.errors.is_empty(), "{report:?}");
    assert_eq!(nas.app.files(FileFilter::default()).await.unwrap().len(), 2);
    assert!(nas.mirrored("1-02 - Tonight.wav").is_some());

    // Going offline does not wait for a sweep either.
    device.add_track(3, "Time Is").await;
    device.add_track(4, "Candy Girl").await;
    device.sync_with(&nas).await;
    nas.patch_storage(json!({ "mirror_max_bytes_per_sec": 1 }))
        .await;
    nas.auto_mirror(true).await;
    eventually("it started", async || nas.status().await.active).await;
    let stopped = tokio::time::timeout(Duration::from_secs(10), nas.app.stop_network());
    stopped.await.unwrap().unwrap();
    assert!(!nas.status().await.active);
}

#[tokio::test(flavor = "multi_thread")]
async fn storages_tell_what_they_lack() {
    let device = Device::start("nas").await;
    device.add_track(1, "Canada").await;
    let folder = device.dir.path().join("archive");
    fs::create_dir(&folder).unwrap();
    device.app.stop_network().await.unwrap(); // nothing runs by itself
    device
        .patch_storage(json!({ "local": { "archive": {
            "path": folder, "mode": "managed", "auto_mirror": true,
        } } }))
        .await;
    let row = async || {
        let rows = device.app.storage_status().await.unwrap();
        let row = rows.into_iter().find(|row| row.name == "archive").unwrap();
        (row.auto_mirror, row.mirror_pending)
    };
    assert_eq!(row().await, (true, Some(1)));
    // Works offline, as the file is on this device.
    assert_eq!(device.app.mirror_now(None).await.unwrap().completed, 1);
    assert_eq!(row().await, (true, Some(0)));
    let rows = device.app.storage_status().await.unwrap();
    assert!(
        rows.iter()
            .all(|row| row.auto_mirror || row.mirror_pending.is_none())
    );
}
