//! Library organization through the compiled binary.

#![cfg(test)]

#[cfg(test)]
mod common;

use common::Device;
use serde_json::{Value, json};

fn names(list: &Value, field: &str) -> Vec<String> {
    let items = list.as_array().unwrap().iter();
    items
        .map(|x| x[field].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn init_is_idempotent() {
    let device = Device::new();
    let first = device.json(&["init"]);
    assert_eq!(device.json(&["init"]), first);
    let info = device.json(&["device", "info"]);
    assert_eq!(info["library_id"], first["library_id"]);
    assert_eq!(info["endpoint_id"], first["device_id"]);
}

#[test]
fn init_can_name_the_device_once() {
    let device = Device::new();
    device.json(&["init", "--name", "nas"]);
    assert_eq!(device.json(&["device", "info"])["name"], "nas");
    device.json(&["init", "--name", "nas"]);
    assert!(
        device
            .error(&["init", "--name", "other"])
            .contains("already exists")
    );
}

#[test]
fn library_can_be_organized_end_to_end() {
    let device = Device::new();
    device.text(&["init"]);
    let artist = device.id(&["artist", "add", "Pink Floyd", "--sort-name", "Floyd"]);
    device.id(&["artist", "alias-add", &artist, "The Pink Floyd"]);
    let group = device.id(&[
        "release-group",
        "add",
        "The Wall",
        "--artist",
        &artist,
        "--type",
        "Album",
    ]);
    let release = device.id(&[
        "release",
        "add",
        "The Wall",
        "--release-group",
        &group,
        "--date",
        "1979-11-30",
        "--format",
        "CD",
    ]);
    let recording = device.id(&["recording", "add", "Hey You", "--duration-ms", "280000"]);
    device.id(&[
        "track",
        "add",
        "--release",
        &release,
        "--recording",
        &recording,
        "--position",
        "1",
        "--disc",
        "2",
    ]);
    let item = device.id(&["inbox", "add", "that wall album", "--kind", "release"]);

    let shown = device.json(&["artist", "show", &artist]);
    assert_eq!(names(&shown["aliases"], "name"), ["The Pink Floyd"]);
    assert_eq!(names(&shown["release_groups"], "primary_type"), ["album"]);
    let shown = device.json(&["release", "show", &release]);
    assert_eq!(names(&shown["tracks"], "title"), ["Hey You"]);
    assert!(
        device
            .text(&["release", "show", &release])
            .contains("2.01 Hey You")
    );

    let found = device.json(&["search", "wall"]);
    assert_eq!(names(&found["release_groups"], "id"), [group.as_str()]);
    assert_eq!(names(&found["releases"], "id"), [release.as_str()]);
    assert_eq!(names(&found["inbox_items"], "id"), [item.as_str()]);
    assert!(
        device
            .text(&["search", "pink", "flo"])
            .contains("Pink Floyd")
    );

    device.text(&[
        "artist",
        "update",
        &artist,
        "--sort-name",
        "",
        "--name",
        "Floyd",
    ]);
    let shown = device.json(&["artist", "show", &artist]);
    assert_eq!(
        (&shown["name"], &shown["sort_name"]),
        (&json!("Floyd"), &Value::Null)
    );

    device.text(&["artist", "delete", &artist]);
    assert_eq!(device.json(&["artist", "list"]), json!([]));
    assert_eq!(device.json(&["search", "floyd"])["artists"], json!([]));
    // References are soft, so what belonged to the artist stays reachable.
    device.text(&["release-group", "show", &group]);
}

#[test]
fn inbox_items_move_between_states() {
    let device = Device::new();
    let target = device.id(&["artist", "add", "Pink Floyd"]);
    let item = device.id(&["inbox", "add", "that wall album", "--kind", "release"]);

    device.text(&["inbox", "resolve", &item, &target]);
    assert_eq!(device.json(&["inbox", "list"]), json!([]));
    let resolved = device.json(&["inbox", "list", "--status", "resolved"]);
    assert_eq!(resolved[0]["resolved_id"], target.as_str());
    device.text(&["inbox", "fail", &item]);
    device.text(&["inbox", "reopen", &item]);
    assert_eq!(
        device.json(&["inbox", "list"])[0]["resolved_id"],
        Value::Null
    );
}

#[test]
fn bad_references_fail_clearly() {
    let device = Device::new();
    let error = device.error(&["artist", "show", "not-a-uuid"]);
    assert!(error.contains("invalid identifier"), "{error}");
    let missing = "01900000-0000-7000-8000-000000000000";
    let error = device.error(&["artist", "show", missing]);
    assert!(
        error.contains(&format!("artist {missing} was not found")),
        "{error}"
    );
    device.error(&["release-group", "add", "X", "--artist", missing]);
    assert_eq!(device.json(&["release-group", "list"]), json!([]));
}

#[test]
fn config_check_is_strict_and_show_is_lenient() {
    let device = Device::new();
    device.text(&["config", "check"]);
    device.text(&["config", "init"]);
    device.text(&["config", "check"]);
    device.error(&["config", "init"]);
    device.text(&["config", "init", "--force"]);

    let file = device.path().join("custom.toml");
    let path = file.to_str().unwrap();
    for (content, key) in [
        ("[log]\nlevle = \"debug\"", "log.levle"),
        ("[log]\nlevel = 5", "log.level"),
    ] {
        std::fs::write(&file, content).unwrap();
        assert!(
            device
                .error(&["--config", path, "config", "check"])
                .contains(key)
        );
        let shown = device.json(&["--config", path, "config", "show"]);
        assert_eq!(shown["log"]["level"], "info");
    }
    std::fs::write(&file, "[log\n").unwrap();
    assert!(
        device
            .error(&["--config", path, "config", "check"])
            .contains(path)
    );
    device.error(&["--config", path, "artist", "list"]);
}

#[test]
fn musicbrainz_commands_are_listed() {
    let help = Device::new().text(&["mb", "--help"]);
    assert!(help.contains("search") && help.contains("import"));
}

#[test]
fn shared_settings_are_shown_and_changed() {
    let device = Device::new();
    device.configure("[playback]\nqueue_max_saved = 9\n");
    let before = std::fs::read_to_string(device.config_path()).unwrap();
    let text = device.text(&["config", "show"]);
    assert!(
        text.contains("playback.queue_max_saved = 9\n") || text.ends_with("= 9\n"),
        "{text}"
    );
    assert!(!text.contains("(synced)") && !device.path().join("data").exists());

    device.text(&["config", "set-shared", "playback.queue_max_saved", "7"]);
    device.text(&[
        "config",
        "set-shared",
        "catalog.providers",
        "discogs, deezer",
    ]);
    let said = device.text(&["config", "set-shared", "catalog.discogs.token", "s3cret"]);
    assert!(!said.contains("s3cret"), "{said}");
    let text = device.text(&["config", "show"]);
    for line in [
        "playback.queue_max_saved = 7 (synced)",
        "catalog.providers = [discogs, deezer] (synced)",
        "catalog.discogs.token = *** (synced)",
    ] {
        assert!(text.contains(line), "{text}");
    }
    let mut show = device.command(&["config", "show"]);
    let shown = show.env("DSOT_PLAYBACK_QUEUE_MAX_SAVED", "5").output();
    let shown = String::from_utf8(shown.unwrap().stdout).unwrap();
    assert!(
        shown.contains("queue_max_saved = 5 (environment)"),
        "{shown}"
    );
    let shown = device.json(&["config", "show"]);
    assert_eq!(shown["playback"]["queue_max_saved"], 7);
    assert_eq!(shown["synced_keys"].as_array().unwrap().len(), 3);
    assert_eq!(shown["env_overridden_keys"], json!([]));
    // Other commands use them too.
    let catalogs = device.json(&["catalog", "providers"]);
    let discogs = catalogs
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "discogs");
    assert_eq!(discogs.unwrap()["available"], true);

    device.text(&["config", "check"]);
    device.error(&["config", "set-shared", "github.repo", "nonsense"]);
    device.error(&["config", "set-shared", "device.name", "x"]);
    device.error(&["config", "unset-shared", "device.name"]);
    device.text(&["config", "unset-shared", "playback.queue_max_saved"]);
    assert_eq!(
        device.json(&["config", "show"])["playback"]["queue_max_saved"],
        9
    );
    assert_eq!(
        std::fs::read_to_string(device.config_path()).unwrap(),
        before
    );
}
