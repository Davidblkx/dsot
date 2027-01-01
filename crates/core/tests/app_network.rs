//! Applications that keep each other in sync, on this machine only.

#![cfg(test)]

use std::path::PathBuf;
use std::time::Duration;

use dsot_core::DsotError;
use dsot_core::app::*;
use dsot_core::config::ConfigLoadOptions;
use dsot_core::model::Artist;
use serde_json::json;
use tempfile::TempDir;

const OFF: &str = "auto_sync_on_start = false\nauto_sync_interval_secs = 0\n\
                   auto_sync_debounce_secs = 0\n";

struct Device {
    dir: TempDir,
    app: App,
}

impl Device {
    async fn start(name: &str, network: &str) -> Self {
        let device = Self::offline(name, network);
        device.app.start_network().await.unwrap();
        device
    }

    fn offline(name: &str, network: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("music");
        std::fs::create_dir(&music).unwrap();
        let config = dir.path().join("config.toml");
        let text = format!(
            "data_dir = '{}'\n[device]\nname = \"{name}\"\n[network]\nrelay_enabled = false\n\
             {network}[storage.local.default]\npath = '{}'\n",
            dir.path().join("data").display(),
            music.display()
        );
        std::fs::write(&config, text).unwrap();
        let app = App::open(ConfigLoadOptions {
            os_config_path: Some(config),
            ..Default::default()
        });
        Self {
            dir,
            app: app.unwrap(),
        }
    }

    async fn join(&self, host: &Self) {
        let ticket = host.app.invite().await.unwrap();
        let report = self.app.pair(&ticket, false).await.unwrap();
        assert_eq!(report.sync.error, None);
    }

    async fn add(&self, name: &str) {
        let input = ArtistInput {
            name: name.into(),
            ..Default::default()
        };
        self.app.create_artist(input).await.unwrap();
    }

    async fn artists(&self) -> Vec<String> {
        let artists = self.app.list::<Artist>().await.unwrap();
        artists.into_iter().map(|artist| artist.name).collect()
    }

    async fn peers(&self) -> Vec<String> {
        let devices = self.app.devices().await.unwrap();
        devices.into_iter().map(|device| device.name).collect()
    }

    fn song(&self) -> PathBuf {
        self.dir.path().join("music/song.mp3")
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
async fn a_third_device_becomes_known_to_all() {
    let x = Device::start("x", OFF).await;
    let y = Device::start("y", OFF).await;
    let z = Device::start("z", OFF).await;
    x.join(&y).await;
    z.join(&y).await;
    eventually("x knows z", async || x.peers().await == ["y", "z"]).await;
    assert_eq!(z.peers().await, ["x", "y"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_network_is_synced_as_a_whole() {
    let x = Device::start("x", OFF).await;
    let y = Device::start("y", OFF).await;
    let z = Device::start("z", OFF).await;
    x.join(&y).await;
    z.join(&y).await;
    eventually("x knows z", async || x.peers().await == ["y", "z"]).await;
    x.add("From X").await;
    z.add("From Z").await;
    let report = y.app.sync_network().await.unwrap();
    assert_eq!((report.peers_synced, report.peers_unreachable), (2, 0));
    assert!(report.cells_received > 0 && report.outcomes.len() == 2);
    assert_eq!(y.artists().await, ["From X", "From Z"]);

    x.app.stop_network().await.unwrap();
    let report = y.app.sync(None).await.unwrap();
    assert_eq!((report.peers_synced, report.peers_unreachable), (1, 1));
    let report = y.app.sync(Some("z".into())).await.unwrap();
    assert_eq!((report.peers_synced, report.cells_sent), (1, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn joining_with_a_library_keeps_the_files() {
    let y = Device::start("y", OFF).await;
    let z = Device::start("z", OFF).await;
    y.add("Theirs").await;
    z.add("Mine").await;
    std::fs::write(z.song(), "audio").unwrap();
    let ticket = y.app.invite().await.unwrap();
    let error = z.app.pair(&ticket, false).await.unwrap_err();
    assert!(matches!(error, DsotError::LibraryNotEmpty { summary, .. } if summary.artists == 1));
    assert_eq!(z.artists().await, ["Mine"]);

    z.app.pair(&ticket, true).await.unwrap();
    assert_eq!(z.artists().await, ["Theirs"]);
    assert_eq!(std::fs::read(z.song()).unwrap(), b"audio");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_library_survives_if_the_other_device_is_offline() {
    let y = Device::start("y", OFF).await;
    let z = Device::start("z", OFF).await;
    z.add("Mine").await;
    let ticket = y.app.invite().await.unwrap();
    y.app.stop_network().await.unwrap();
    z.app.pair(&ticket, true).await.unwrap_err();
    assert_eq!(z.artists().await, ["Mine"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_spread_by_themselves() {
    let quick = OFF.replace("debounce_secs = 0", "debounce_secs = 1");
    let x = Device::start("x", &quick).await;
    let y = Device::start("y", OFF).await;
    x.join(&y).await;
    for name in ["A", "B", "C"] {
        x.add(name).await;
    }
    eventually("y has all", async || y.artists().await == ["A", "B", "C"]).await;
}

/// Without relays, devices only find those they were connected to since the
/// start. So pair in the short time before the first sync, which a busy machine
/// may miss.
#[tokio::test(flavor = "multi_thread")]
async fn devices_catch_up_after_the_start() {
    for _ in 0..3 {
        let y = Device::start("y", OFF).await;
        let x = Device::start("x", &OFF.replace("start = false", "start = true")).await;
        x.join(&y).await;
        y.add("New").await;
        tokio::time::sleep(Duration::from_secs(4)).await;
        if x.artists().await == ["New"] {
            return;
        }
    }
    panic!("never synced after the start");
}

#[tokio::test(flavor = "multi_thread")]
async fn regular_syncs_can_be_switched_on_while_running() {
    let x = Device::start("x", OFF).await;
    let y = Device::start("y", OFF).await;
    x.join(&y).await;
    y.add("New").await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(x.artists().await.is_empty(), "everything is off");
    let patch = json!({ "network": { "auto_sync_interval_secs": 1 } });
    let change = x.app.patch_config(serde_json::from_value(patch).unwrap());
    assert!(!change.await.unwrap().restart_required);
    eventually("x has it", async || x.artists().await == ["New"]).await;

    // Nothing runs any more once the network is off.
    x.app.stop_network().await.unwrap();
    y.add("Later").await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(x.artists().await, ["New"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn renamed_devices_propagate_their_new_name() {
    let quick = OFF.replace("debounce_secs = 0", "debounce_secs = 1");
    let x = Device::start("old-laptop", &quick).await;
    let y = Device::start("server", OFF).await;

    // Renaming before pairing must not add data that blocks joining.
    let patch = json!({ "device": { "name": "laptop" } });
    x.app
        .patch_config(serde_json::from_value(patch).unwrap())
        .await
        .unwrap();
    x.join(&y).await;
    assert_eq!(y.peers().await, ["laptop"]);

    // Renaming after pairing updates the synced registry and spreads automatically.
    let patch = json!({ "device": { "name": "studio-laptop" } });
    x.app
        .patch_config(serde_json::from_value(patch).unwrap())
        .await
        .unwrap();
    eventually("y sees new name", async || {
        y.peers().await == ["studio-laptop"]
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_added_to_a_shared_queue_arrives_at_once() {
    // Far too slow for this test, unlike changes to queues.
    let slow = OFF.replace("debounce_secs = 0", "debounce_secs = 600");
    let pi = Device::start("pi", &slow).await;
    let phone = Device::start("phone", &slow).await;
    let mut ids = Vec::new();
    for title in ["A", "B"] {
        let input = RecordingInput {
            title: title.into(),
            ..Default::default()
        };
        ids.push(pi.app.create_recording(input).await.unwrap().id);
    }
    let request = StartQueueRequest {
        recordings: ids[..1].to_vec(),
        ..Default::default()
    };
    let started = pi.app.start_queue(request).await.unwrap();
    assert_eq!(started.queue.device_name, "pi");
    phone.join(&pi).await;

    let listed = phone.app.list_queues().await.unwrap();
    assert!(listed[0].queue.live && !listed[0].is_active_here);
    phone.app.resume_queue(listed[0].queue.id).await.unwrap();
    phone.app.enqueue_end(ids[1..].to_vec()).await.unwrap();
    eventually("the other device has it", async || {
        let active = pi.app.active_queue().await.unwrap().unwrap();
        active.items.len() == 2 && active.queue.active_item_id == started.queue.active_item_id
    })
    .await;
}
