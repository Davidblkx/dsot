use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use crate::config::{LogLevel, StorageMode, load};

mod mirroring;
mod playback;

const TEXT: &str = r#"# My server

[device]
name = "nas" # in the cellar

[log]
# How much
level = "info"
# Where to
file = "/var/log/dsot.log"   # rotated

[musicbrainz]
contact = "me@example.com"

# The big disk
[storage.local.big]
path = "/mnt/big"
mode = "managed" # careful

# The old bucket
[storage.s3.old]
bucket = "old"
access_key_id = "id"
secret_access_key = "s3cret"

# About Discogs
[catalog.discogs]
token = "t0ken"
"#;

struct Setup {
    dir: TempDir,
}

impl Setup {
    fn new(text: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.toml"), text).unwrap();
        Self { dir }
    }

    fn path(&self) -> PathBuf {
        self.dir.path().join("config.toml")
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.path()).unwrap()
    }

    fn apply(&self, patch: Value) -> Result<ConfigLoadResult> {
        let options = ConfigLoadOptions {
            os_config_path: Some(self.path()),
            ..Default::default()
        };
        ConfigEditor::new(&options).apply(&serde_json::from_value(patch).unwrap())
    }

    /// Nothing but the configuration file may be left in the folder.
    fn files(&self) -> usize {
        self.dir.path().read_dir().unwrap().count()
    }
}

#[test]
fn values_change_and_everything_else_stays() {
    let setup = Setup::new(TEXT);
    let result = setup
        .apply(json!({
            "device": { "name": "attic" },
            "log": { "level": "debug", "file": "/tmp/x.log" },
            "storage": { "local": { "big": { "mode": "read_only" } } },
        }))
        .unwrap();
    assert_eq!(result.warnings, []);
    assert_eq!(result.config.device.name, "attic");
    assert_eq!(result.config.log.level, LogLevel::Debug);
    let volume = &result.config.storage.local["big"];
    assert_eq!(volume.mode, StorageMode::ReadOnly);
    let expected = TEXT
        .replace("\"nas\"", "\"attic\"")
        .replace("\"info\"", "\"debug\"")
        .replace("/var/log/dsot.log", "/tmp/x.log")
        .replace("\"managed\"", "\"read_only\"");
    assert_eq!(setup.text(), expected);
}

#[test]
fn automatic_syncs_are_edited() {
    let setup = Setup::new("[network]\nauto_sync_interval_secs = 60 # often\n");
    let patch = json!({ "network": {
        "auto_sync_on_start": false, "auto_sync_interval_secs": 0, "auto_sync_debounce_secs": 5,
    } });
    let network = setup.apply(patch).unwrap().config.network;
    assert!(!network.auto_sync_on_start);
    assert_eq!(network.auto_sync_interval_secs, 0);
    assert_eq!(network.auto_sync_debounce_secs, 5);
    let text = setup.text();
    assert!(
        text.contains("auto_sync_interval_secs = 0 # often"),
        "{text}"
    );
}

#[test]
fn an_empty_patch_changes_nothing() {
    let setup = Setup::new(TEXT);
    let patch = json!({ "log": {}, "http": {}, "network": {}, "storage": {}, "catalog": {} });
    setup.apply(patch).unwrap();
    assert_eq!(setup.text(), TEXT);
}

#[test]
fn cleared_settings_leave_their_comments() {
    let setup = Setup::new(TEXT);
    let result = setup
        .apply(json!({
            "log": { "file": null },
            "musicbrainz": { "contact": null, "base_url": null },
            "http": { "web_dir": null },
        }))
        .unwrap();
    assert_eq!(result.config.log.file, None);
    assert_eq!(result.config.musicbrainz.contact, None);
    let expected = TEXT
        .replace("file = \"/var/log/dsot.log\"   # rotated\n", "")
        .replace("contact = \"me@example.com\"\n", "");
    assert_eq!(setup.text(), expected);
}

#[test]
fn storages_are_added_changed_and_removed() {
    let setup = Setup::new(TEXT);
    let result = setup
        .apply(json!({ "storage": {
            "cache_max_bytes": 5000,
            "local": { "usb stick": { "path": "/mnt/usb", "priority": 5 } },
            "s3": { "new": { "bucket": "b", "secret_access_key": "x", "path_style": true } },
            "remove_local": ["big"],
            "remove_s3": ["old"],
        } }))
        .unwrap();
    let storage = &result.config.storage;
    assert_eq!(result.warnings, []);
    assert_eq!(storage.cache_max_bytes, 5000);
    assert_eq!(storage.local["usb stick"].priority, 5);
    assert!(!storage.local.contains_key("big") && !storage.s3.contains_key("old"));
    assert!(storage.s3["new"].path_style);
    let text = setup.text();
    for kept in [
        "# My server",
        "# The big disk",
        "# The old bucket",
        "# About Discogs",
    ] {
        assert!(text.contains(kept), "{text}");
    }
    for gone in ["/mnt/big", "careful", "s3cret", "removed"] {
        assert!(!text.contains(gone), "{text}");
    }
    let error = setup.apply(json!({ "storage": { "remove_local": ["big"] } }));
    assert!(matches!(error, Err(DsotError::BackendNotConfigured(name)) if name == "big"));
}

#[test]
fn invalid_values_leave_the_file_alone() {
    let setup = Setup::new(TEXT);
    for (patch, key) in [
        (json!({ "http": { "bind": "not-an-addr" } }), "http.bind"),
        (json!({ "device": { "name": " " } }), "device.name"),
        (
            json!({ "catalog": { "providers": ["spotify"] } }),
            "catalog.providers",
        ),
        (
            json!({ "storage": { "local": { "x": {} } } }),
            "storage.local.x.path",
        ),
        (
            json!({ "storage": { "local": { "peers": { "path": "/x" } } } }),
            "storage.local.peers",
        ),
    ] {
        let error = setup.apply(patch).unwrap_err();
        assert!(matches!(&error, DsotError::ConfigRejected(text) if text.contains(key)));
        assert_eq!(setup.text(), TEXT);
        assert_eq!(setup.files(), 1);
    }
    let unknown = serde_json::from_value::<ConfigPatch>(json!({ "log": { "lvl": "info" } }));
    assert!(unknown.is_err());
}

#[test]
fn older_problems_do_not_prevent_changes() {
    let setup = Setup::new("[log]\nlevel = 5\n");
    let result = setup.apply(json!({ "device": { "name": "x" } })).unwrap();
    assert_eq!(result.warnings.len(), 1);
    let result = setup.apply(json!({ "log": { "level": "warn" } })).unwrap();
    assert_eq!(result.warnings, []);
}

#[test]
fn hidden_secrets_are_never_written() {
    let setup = Setup::new(TEXT);
    let secret = |token: Value| json!({ "catalog": { "discogs": { "token": token } } });
    for placeholder in ["***", "[REDACTED]"] {
        setup.apply(secret(json!(placeholder))).unwrap();
        assert_eq!(setup.text(), TEXT);
    }
    let result = setup.apply(secret(json!("n3w"))).unwrap();
    assert!(setup.text().contains("token = \"n3w\""));
    let shown = serde_json::to_value(&result.config).unwrap();
    assert_eq!(shown["catalog"]["discogs"]["token"], "***");
    assert_eq!(shown["storage"]["s3"]["old"]["access_key_id"], "***");
    assert_eq!(shown["storage"]["s3"]["old"]["secret_access_key"], "***");
    let shown = shown.to_string();
    assert!(!shown.contains("n3w") && !shown.contains("s3cret"));
    let result = setup.apply(secret(Value::Null)).unwrap();
    assert_eq!(result.config.catalog.discogs.token, None);
}

#[test]
fn github_is_edited() {
    let setup = Setup::new("[github] # reports\ntoken = \"t0ken\" # mine\nrepo = \"a/b\"\n");
    let patch = |github: Value| setup.apply(json!({ "github": github }));
    let result = patch(json!({
        "token": "***", "repo": "https://github.com/c/d", "default_labels": ["app"],
        "base_url": null,
    }));
    let github = result.unwrap().config.github;
    assert_eq!(
        (github.repo.as_str(), github.default_labels),
        ("c/d", vec!["app".into()])
    );
    let text = setup.text();
    assert!(
        text.starts_with("[github] # reports\ntoken = \"t0ken\" # mine\n"),
        "{text}"
    );
    patch(json!({ "token": "[REDACTED]", "repo": "nonsense" })).unwrap_err();
    assert_eq!(setup.text(), text);
    assert_eq!(
        patch(json!({ "token": null })).unwrap().config.github.token,
        None
    );
}

#[test]
fn inline_tables_can_be_edited() {
    let setup = Setup::new("log = { level = \"warn\", file = \"/x\" }\ndevice.name = \"a\" # b\n");
    setup
        .apply(json!({ "log": { "file": null }, "device": { "name": "c" } }))
        .unwrap();
    let text = setup.text();
    assert!(
        text.contains("level = \"warn\"") && !text.contains("file"),
        "{text}"
    );
    assert!(text.contains("device.name = \"c\" # b"), "{text}");
}

#[test]
fn a_missing_file_starts_as_the_template() {
    let dir = tempfile::tempdir().unwrap();
    let options = ConfigLoadOptions {
        os_config_path: Some(dir.path().join("new/config.toml")),
        ..Default::default()
    };
    let editor = ConfigEditor::new(&options);
    let patch = json!({
        "device": { "name": "x" },
        "storage": { "local": { "usb": { "path": "/mnt/usb" } } },
        "http": { "enabled": true },
    });
    let patch = serde_json::from_value(patch).unwrap();
    let result = editor.apply(&patch).unwrap();
    assert_eq!(result, load(&options).unwrap());
    assert!(result.config.http.enabled && result.warnings.is_empty());
    let text = std::fs::read_to_string(editor.path().unwrap()).unwrap();
    for line in DEFAULT_CONFIG_TEMPLATE.lines() {
        assert!(text.contains(line), "{line} is missing in {text}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata = std::fs::metadata(editor.path().unwrap()).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    }
}
