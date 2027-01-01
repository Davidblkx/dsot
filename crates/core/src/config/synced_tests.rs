use serde_json::json;

use super::super::{ConfigLoadOptions, load};
use super::*;

fn local(text: &str, env: &[(&str, &str)]) -> ConfigLoadResult {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    let options = ConfigLoadOptions {
        config_path: Some(path),
        env: env.collect(),
        ..Default::default()
    };
    load(&options).unwrap()
}

fn shared(values: Json) -> SyncedSettings {
    let Json::Object(values) = values else {
        panic!("expected an object");
    };
    let values = values.into_iter();
    SyncedSettings(
        values
            .map(|(k, v)| (k, (!v.is_null()).then_some(v)))
            .collect(),
    )
}

fn patch(json: Json) -> ConfigPatch {
    serde_json::from_value(json).unwrap()
}

#[test]
fn every_shared_key_is_a_setting() {
    for key in SYNCED_KEYS {
        assert!(
            extract::FIELDS.iter().any(|(path, _)| *path == key),
            "{key}"
        );
        assert!(SECTIONS.iter().any(|section| key.starts_with(section)));
    }
}

#[test]
fn the_environment_wins_then_shared_then_the_file_then_defaults() {
    let file = "[playback]\nqueue_max_saved = 1\nqueue_prune_min_tracks = 1\n\
                queue_prune_min_duration_secs = 1\n[catalog.deezer]\nbase_url = \"http://x\"";
    let local = local(file, &[("DSOT_PLAYBACK_QUEUE_MAX_SAVED", "3")]);
    let settings = shared(json!({
        "playback.queue_max_saved": 2, "playback.queue_prune_min_tracks": 2,
        "catalog.deezer.enabled": false, "from.the.future": 1,
    }));
    let result = local.with_synced(&settings);
    let playback = result.config.playback;
    assert_eq!(playback.queue_max_saved, 3);
    assert_eq!(playback.queue_prune_min_tracks, 2);
    assert_eq!(playback.queue_prune_min_duration_secs, 1);
    assert!(!result.config.catalog.deezer.enabled);
    assert_eq!(
        result.config.catalog.deezer.base_url.as_deref(),
        Some("http://x")
    );
    assert!(result.config.catalog.discogs.enabled);
    assert_eq!(result.env_overridden_keys, ["playback.queue_max_saved"]);
    assert_eq!(result.synced_keys.len(), 3, "{:?}", result.synced_keys);
    assert_eq!(result.warnings, []);
    let raw = result.config.get_raw("playback.queue_prune_min_tracks");
    assert_eq!(raw, Value::Integer(2));
    assert_eq!(local.with_synced(&SyncedSettings::default()), local);
}

#[test]
fn an_empty_variable_does_not_hide_a_shared_value() {
    let local = local("", &[("DSOT_DISCOGS_TOKEN", "")]);
    assert!(local.env_overridden_keys.is_empty());
    let result = local.with_synced(&shared(json!({ "catalog.discogs.token": "t" })));
    assert_eq!(result.config.catalog.discogs.token.unwrap().expose(), "t");
}

#[test]
fn unset_settings_do_not_come_back_from_the_file() {
    let local = local("[github]\ntoken = \"old\"\nrepo = \"me/x\"", &[]);
    let result = local.with_synced(&shared(json!({ "github.token": null })));
    assert_eq!(result.config.github.token, None);
    assert_eq!(result.config.github.repo, "me/x");
}

#[test]
fn shared_values_that_are_not_valid_are_skipped() {
    let file = "[playback]\nqueue_max_saved = 7\nqueue_prune_min_tracks = \"x\"";
    let settings = shared(json!({
        "playback.queue_max_saved": "many", "playback.queue_prune_min_tracks": -1,
        "catalog.providers": ["tidal", "deezer"],
    }));
    let result = local(file, &[]).with_synced(&settings);
    assert_eq!(result.config.playback.queue_max_saved, 7);
    assert_eq!(result.config.playback.queue_prune_min_tracks, 4);
    assert_eq!(result.config.catalog.providers, ["deezer"]);
    let mut keys: Vec<_> = result.warnings.iter().map(ConfigWarning::key).collect();
    keys.sort_unstable();
    let expected = [
        "catalog.providers[0]",
        "playback.queue_max_saved",
        "playback.queue_prune_min_tracks",
    ];
    assert_eq!(keys, expected);
}

#[test]
fn patches_are_split() {
    let mut mixed = patch(json!({
        "device": { "name": "desk" },
        "catalog": { "deezer": { "enabled": false, "base_url": "http://x" },
                     "discogs": { "token": "***" }, "providers": [] },
        "github": { "token": "", "base_url": null, "default_labels": ["a"] },
        "musicbrainz": { "contact": "me" },
        "playback": { "queue_max_saved": 0 },
    }));
    let expected = shared(json!({
        "catalog.deezer.enabled": false, "catalog.providers": [], "github.token": null,
        "github.base_url": null, "github.default_labels": ["a"],
        "musicbrainz.contact": "me", "playback.queue_max_saved": 0,
    }));
    assert_eq!(mixed.take_synced().unwrap(), expected);
    let rest = json!({
        "device": { "name": "desk" }, "catalog": { "deezer": { "base_url": "http://x" } },
    });
    assert_eq!(mixed, patch(rest));
}

#[test]
fn values_are_checked_before_they_are_shared() {
    for (section, values) in [
        ("github", json!({ "repo": "nonsense" })),
        ("github", json!({ "default_labels": [" "] })),
        ("catalog", json!({ "providers": ["deezer", "tidal"] })),
        ("musicbrainz", json!({ "base_url": "ftp://x" })),
        ("musicbrainz", json!({ "contact": "" })),
    ] {
        let error = patch(json!({ section: values })).take_synced().unwrap_err();
        assert!(matches!(error, DsotError::ConfigRejected(_)), "{error}");
        assert!(error.to_string().contains(section), "{error}");
    }
}

#[test]
fn text_is_read_like_a_variable() {
    for (key, text, value) in [
        (
            "catalog.providers",
            "deezer, discogs",
            json!(["deezer", "discogs"]),
        ),
        ("github.default_labels", "", json!([])),
        ("catalog.deezer.enabled", "0", json!(false)),
        ("playback.queue_max_saved", "12", json!(12)),
        ("github.token", "", Json::Null),
    ] {
        let parsed = parse_synced_setting(key, text).unwrap();
        assert_eq!(parsed, shared(json!({ key: value })), "{key}");
    }
    assert!(parse_synced_setting("playback.queue_max_saved", "x").is_err());
    let error = parse_synced_setting("device.name", "x").unwrap_err();
    assert!(error.to_string().contains("not a shared setting"));
}
