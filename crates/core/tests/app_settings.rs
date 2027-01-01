//! Settings that all devices share, on this machine only.

#![cfg(test)]

use std::path::PathBuf;
use std::time::Duration;

use dsot_core::app::App;
use dsot_core::config::{ConfigLoadOptions, ConfigPatch};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Device {
    dir: TempDir,
    app: App,
    sources: ConfigLoadOptions,
}

impl Device {
    fn new(name: &str, more: &str, env: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.toml");
        let text = format!(
            "data_dir = '{}'\n[device]\nname = \"{name}\"\n[network]\nrelay_enabled = false\n\
             auto_sync_on_start = false\nauto_sync_interval_secs = 0\n\
             auto_sync_debounce_secs = 0\n[storage.local.default]\npath = '{}'\n{more}",
            dir.path().join("data").display(),
            dir.path().join("music").display()
        );
        std::fs::create_dir(dir.path().join("music")).unwrap();
        std::fs::write(&config, text).unwrap();
        let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        let sources = ConfigLoadOptions {
            os_config_path: Some(config),
            env: env.collect(),
            ..Default::default()
        };
        let app = App::open(sources.clone()).unwrap();
        Self { dir, app, sources }
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("config.toml")
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }

    async fn patch(&self, patch: Value) -> dsot_core::app::ConfigChange {
        let patch: ConfigPatch = serde_json::from_value(patch).unwrap();
        self.app.patch_config(patch).await.unwrap()
    }

    fn can_use(&self, catalog: &str) -> bool {
        let catalogs = self.app.catalog_providers();
        catalogs.iter().any(|c| c.name == catalog && c.available)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_reach_running_devices() {
    let a = Device::new("a", "", &[]);
    let b = Device::new("b", "", &[("DSOT_GITHUB_REPO", "b/own")]);
    a.app.start_network().await.unwrap();
    b.app.start_network().await.unwrap();
    let ticket = a.app.invite().await.unwrap();
    b.app.pair(&ticket, false).await.unwrap();
    let files = (a.text(), b.text());
    assert!(!b.can_use("discogs"));

    let change = a.patch(json!({
        "playback": { "queue_max_saved": 7 },
        "catalog": { "providers": ["discogs"], "discogs": { "token": "s3cret" } },
        "github": { "repo": "a/shared", "token": "t0ken" },
    }));
    let change = change.await;
    assert!(!change.restart_required);
    assert!(a.can_use("discogs"));
    b.app.sync_network().await.unwrap();

    let view = b.app.config_view();
    assert_eq!(view.config.playback.queue_max_saved, 7);
    assert_eq!(view.config.catalog.providers, ["discogs"]);
    assert_eq!(view.config.github.repo, "b/own");
    assert_eq!(view.env_overridden_keys, ["github.repo"]);
    assert!(view.synced_keys.contains(&"github.repo".to_string()));
    assert!(b.can_use("discogs") && b.app.github_status().configured);
    for shown in [
        serde_json::to_string(&view).unwrap(),
        serde_json::to_string(&change).unwrap(),
        format!("{view:?}{change:?}"),
    ] {
        assert!(
            !shown.contains("s3cret") && !shown.contains("t0ken"),
            "{shown}"
        );
    }
    assert_eq!((a.text(), b.text()), files);

    // This time, the other device starts the sync.
    b.patch(json!({ "github": { "token": "" }, "playback": { "queue_max_saved": 8 } }))
        .await;
    b.app.sync_network().await.unwrap();
    for _ in 0..100 {
        if a.app.config().playback.queue_max_saved == 8 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(a.app.config().playback.queue_max_saved, 8);
    assert!(!a.app.github_status().configured);
    a.app.stop_network().await.unwrap();
    b.app.stop_network().await.unwrap();
}

#[tokio::test]
async fn patches_can_change_both_kinds_of_settings() {
    let device = Device::new("a", "[playback]\nqueue_max_saved = 9\n", &[]);
    assert_eq!(device.app.config().playback.queue_max_saved, 9);
    let change = device.patch(json!({
        "device": { "name": "b" }, "playback": { "queue_max_saved": 3 },
    }));
    assert!(change.await.restart_required);
    assert!(device.text().contains("name = \"b\"") && device.text().contains("saved = 9"));
    let Device { dir, app, sources } = device;
    let config = app.config();
    assert_eq!(
        (config.device.name.as_str(), config.playback.queue_max_saved),
        ("b", 3)
    );
    drop(app);
    let app = App::open(sources).unwrap();
    assert_eq!(app.config().playback.queue_max_saved, 3);
    assert_eq!(app.started_with().playback.queue_max_saved, 3);
    drop(dir);
}

#[tokio::test]
async fn nothing_changes_if_any_value_is_not_valid() {
    let device = Device::new("a", "", &[]);
    let before = (device.text(), device.app.config());
    for patch in [
        json!({ "device": { "name": "b" }, "github": { "repo": "x" } }),
        json!({ "device": { "name": " " }, "github": { "repo": "x/y" } }),
    ] {
        let patch: ConfigPatch = serde_json::from_value(patch).unwrap();
        assert!(device.app.patch_config(patch).await.is_err());
        assert_eq!((device.text(), device.app.config()), before);
    }
}

#[tokio::test]
async fn shared_settings_need_no_file() {
    let device = Device::new("a", "", &[]);
    std::fs::remove_file(device.file()).unwrap();
    let change = device.patch(json!({ "musicbrainz": { "contact": "me" } }));
    let contact = change.await.view.config.musicbrainz.contact;
    assert_eq!(contact.as_deref(), Some("me"));
    assert!(!device.file().exists());
}
