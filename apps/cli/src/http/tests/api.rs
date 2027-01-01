//! Everything that needs a login, tried without one.

use super::catalog::id;
use super::*;

#[tokio::test]
async fn library_entries_are_managed() {
    let server = Server::open();
    let artist = server.create("/artists", json!({ "name": "Low" })).await;
    let group = json!({ "artist_id": artist, "title": "Trust", "primary_type": "album" });
    let group = server.create("/release-groups", group).await;
    let release = json!({ "release_group_id": group, "title": "Trust" });
    let release = server.create("/releases", release).await;
    let recording = json!({ "title": "Canada", "duration_ms": 1000 });
    let recording = server.create("/recordings", recording).await;
    let track = json!({ "release_id": release, "recording_id": recording, "position": 1 });
    let track = server.create("/tracks", track).await;

    let shown = server.get(&format!("/releases/{release}")).await;
    assert_eq!(shown["artist"]["name"], "Low");
    assert_eq!(shown["tracks"][0]["duration_ms"], 1000);
    for (path, count) in [
        (format!("/release-groups?artist={artist}"), 1),
        (format!("/releases?artist={artist}"), 1),
        (format!("/tracks?release={release}"), 1),
        ("/recordings".to_string(), 1),
    ] {
        assert_eq!(server.get(&path).await.as_array().unwrap().len(), count);
    }
    let found = server.get("/search?q=can").await;
    assert_eq!(found["recordings"][0]["id"], recording.as_str());

    let path = format!("/artists/{artist}");
    let change = json!({ "disambiguation": "Duluth" });
    assert_eq!(server.call("PATCH", &path, change).await.0, 200);
    server
        .create(&format!("{path}/aliases"), json!({ "name": "LOW" }))
        .await;
    let shown = server.get(&path).await;
    assert_eq!(shown["disambiguation"], "Duluth");
    assert_eq!(shown["aliases"][0]["name"], "LOW");
    let delete = format!("/tracks/{track}");
    let deleted = server.call("DELETE", &delete, Value::Null).await;
    assert_eq!(deleted, (200, json!({ "deleted": track })));
    assert_eq!(server.call("DELETE", &path, Value::Null).await.0, 200);
    assert_eq!(server.call("GET", &path, Value::Null).await.0, 404);
}

#[tokio::test]
async fn problems_are_reported_as_json() {
    let server = Server::open();
    let missing = "/artists/0193c8a0-0000-7000-8000-000000000000";
    for (method, path, body, status) in [
        ("GET", missing, Value::Null, 404),
        ("GET", "/artists/bogus", Value::Null, 400),
        ("GET", "/releases?artist=bogus", Value::Null, 400),
        ("GET", "/nothing", Value::Null, 404),
        ("PUT", "/artists", Value::Null, 405),
        ("POST", "/artists", json!({ "name": "" }), 400),
        ("POST", "/artists", json!({ "nom": "x" }), 422),
        ("POST", "/inbox", Value::Null, 422),
        ("GET", "/inbox?status=lost", Value::Null, 400),
        ("POST", "/devices/invite", Value::Null, 503),
        ("POST", "/devices/pair", json!({ "ticket": "x" }), 400),
        ("GET", "/storage/dangling?volume=usb", Value::Null, 404),
        ("POST", "/storage/dangling/delete", json!({}), 422),
        ("POST", "/storage/organize", json!({ "volume": "usb" }), 404),
        ("POST", "/storage/mirror", Value::Null, 400),
        ("POST", "/storage/mirror", json!({ "volume": "usb" }), 404),
        ("POST", "/files/import", json!({ "path": "x" }), 400),
        ("PATCH", "/config", json!({ "http": { "bind": "x" } }), 400),
        ("PATCH", "/config", json!({ "htp": {} }), 422),
    ] {
        let (found, error) = server.call(method, path, body).await;
        assert_eq!(found, status, "{method} {path}: {error}");
        let message = error["error"]["message"].as_str().unwrap();
        assert!(!message.is_empty() && error["error"]["code"].is_string());
    }
    let form = Request::post("/api/v1/artists")
        .header("host", "localhost")
        .body(Body::from("name=x"))
        .unwrap();
    assert_eq!(server.send(form).await.status(), 415);
}

#[tokio::test]
async fn catalogs_and_the_inbox() {
    let server = Server::open();
    assert_eq!(server.get("/catalog/providers").await[0]["available"], true);
    let found = server.get("/catalog/search?q=Trust&limit=5").await;
    assert_eq!(found["results"][0]["external_id"], id(1));
    let body = json!({ "release_ref": format!("musicbrainz:{}", id(1)) });
    let (status, imported) = server.call("POST", "/catalog/import", body).await;
    assert_eq!((status, &imported["track_count"]), (200, &json!(1)));

    let note = json!({ "kind": "link", "content": "https://example.com" });
    let note = server.create("/inbox", note).await;
    let target = json!({ "target_id": imported["release"]["id"] });
    let steps = [
        ("resolve", target, "resolved"),
        ("fail", Value::Null, "failed"),
    ];
    for (action, body, status) in steps {
        let (_, item) = server
            .call("POST", &format!("/inbox/{note}/{action}"), body)
            .await;
        assert_eq!(item["status"], status);
        let listed = server.get(&format!("/inbox?status={status}")).await;
        assert_eq!(listed[0]["id"], note.as_str());
    }
    let reopen = format!("/inbox/{note}/reopen");
    assert_eq!(server.call("POST", &reopen, Value::Null).await.0, 200);
    let path = format!("/inbox/{note}");
    assert_eq!(server.call("DELETE", &path, Value::Null).await.0, 200);
    assert_eq!(server.get("/inbox").await, json!([]));
}

#[tokio::test]
async fn storages_devices_and_configuration() {
    let server = Server::open();
    let status = server.get("/storage/status").await;
    let names: Vec<_> = status
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["name"])
        .collect();
    assert_eq!(names, ["default", "_cache", "peers"]);
    let (_, scan) = server.call("POST", "/storage/scan", Value::Null).await;
    assert_eq!(scan["volumes_scanned"], json!(["default"]));
    let body = json!({ "volume": "default", "dry_run": true });
    let (_, plan) = server.call("POST", "/storage/organize", body).await;
    assert_eq!(plan["planned"], json!([]));
    assert_eq!(server.get("/files?volume=default").await, json!([]));
    assert_eq!(server.get("/files/cache").await["files"], 0);
    let (status, _) = server.call("POST", "/files/cache/prune", Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(server.get("/devices").await["this"]["online"], false);

    let file = server.dir.path().join("music/old.mp3");
    std::fs::write(&file, "audio").unwrap();
    let found = server.get("/storage/dangling?volume=default").await;
    assert_eq!(found["files"][0]["relative_path"], "old.mp3");
    let body = json!({ "files": [{ "volume": "default", "relative_path": "old.mp3" }] });
    let deleted = server.call("POST", "/storage/dangling/delete", body).await;
    assert_eq!((deleted.0, &deleted.1["freed_bytes"]), (200, &json!(5)));
    assert!(!file.exists());

    let shown = server.get("/config").await;
    assert_eq!(shown["config"]["catalog"]["discogs"]["token"], "***");
    let patch = json!({ "device": { "name": "nas" }, "http": { "web_dir": null } });
    let (status, change) = server.call("PATCH", "/config", patch).await;
    assert_eq!((status, &change["restart_required"]), (200, &json!(true)));
    assert_eq!(server.get("/health").await["device_name"], "nas");
    let text = std::fs::read_to_string(server.dir.path().join("config.toml")).unwrap();
    assert!(text.starts_with("# mine\n") && text.contains("t0ken"));
}

#[tokio::test]
async fn shared_settings_are_kept_in_the_library() {
    let server = Server::open();
    let path = server.dir.path().join("config.toml");
    let before = std::fs::read_to_string(&path).unwrap();
    let patch = json!({
        "playback": { "queue_max_saved": 7 },
        "catalog": { "discogs": { "token": "s3cret" } },
        "github": { "repo": "me/music", "token": "s3cret" },
    });
    let (status, change) = server.call("PATCH", "/config", patch).await;
    assert_eq!((status, &change["restart_required"]), (200, &json!(false)));
    let shown = server.get("/config").await;
    let keys = [
        "playback.queue_max_saved",
        "catalog.discogs.token",
        "github.token",
        "github.repo",
    ];
    assert_eq!(shown["synced_keys"], json!(keys));
    assert_eq!(shown["env_overridden_keys"], json!([]));
    assert_eq!(shown["config"]["playback"]["queue_max_saved"], 7);
    assert_eq!(shown["config"]["github"]["repo"], "me/music");
    assert_eq!(shown["config"]["github"]["token"], "***");
    assert!(!format!("{change}{shown}").contains("s3cret"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    // One bad value, and nothing is changed.
    let patch = json!({ "playback": { "queue_max_saved": 1 }, "github": { "repo": "x" } });
    let (status, error) = server.call("PATCH", "/config", patch).await;
    assert!(
        status == 400
            && error["error"]["message"]
                .to_string()
                .contains("github.repo")
    );
    assert_eq!(server.get("/config").await, shown);
    let patch = json!({ "playback": { "queue_max_saved": 2 }, "device": { "name": "nas" } });
    let (_, change) = server.call("PATCH", "/config", patch).await;
    assert_eq!(change["restart_required"], true);
    assert_eq!(change["config"]["playback"]["queue_max_saved"], 2);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("nas") && !text.contains("queue_max_saved"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_library_is_only_replaced_if_asked_to() {
    let online = "[network]\nrelay_enabled = false";
    let (host, host_app) = Server::with("auth_required = false", online);
    let (joiner, joiner_app) = Server::with("auth_required = false", online);
    host_app.start_network().await.unwrap();
    joiner_app.start_network().await.unwrap();
    joiner.create("/artists", json!({ "name": "Low" })).await;
    let (_, invite) = host.call("POST", "/devices/invite", Value::Null).await;

    let body = json!({ "ticket": invite["ticket"] });
    let (status, error) = joiner.call("POST", "/devices/pair", body).await;
    assert_eq!(
        (status, &error["error"]["code"]),
        (409, &json!("library_not_empty"))
    );
    assert_eq!(error["error"]["details"]["artists"], 1);
    assert_eq!(error["error"]["details"]["paired_devices"], 0);

    let body = json!({ "ticket": invite["ticket"], "replace": true });
    let (status, report) = joiner.call("POST", "/devices/pair", body).await;
    assert_eq!((status, &report["sync"]["error"]), (200, &Value::Null));
    assert_eq!(joiner.get("/artists").await, json!([]));
    let (status, report) = joiner.call("POST", "/sync", Value::Null).await;
    assert_eq!((status, &report["peers_synced"]), (200, &json!(1)));
    assert_eq!(report["outcomes"].as_array().unwrap().len(), 1);
    joiner_app.stop_network().await.unwrap();
    host_app.stop_network().await.unwrap();
}

#[tokio::test]
async fn storages_are_mirrored_on_request() {
    let server = Server::open();
    let archive = server.dir.path().join("archive");
    std::fs::create_dir(&archive).unwrap();
    std::fs::write(server.dir.path().join("music/a.wav"), wav()).unwrap();
    server.call("POST", "/storage/scan", Value::Null).await;
    let archive = json!({ "path": archive, "mode": "managed", "auto_mirror": true });
    let patch = json!({ "storage": { "local": { "archive": archive } } });
    assert_eq!(server.call("PATCH", "/config", patch).await.0, 200);

    let before = server.get("/storage/mirror/status").await;
    assert_eq!(before["enabled_volumes"], json!(["archive"]));
    assert_eq!(
        (&before["pending"], &before["active"]),
        (&json!(1), &json!(false))
    );
    let (status, report) = server
        .call("POST", "/storage/mirror", json!({ "volume": null }))
        .await;
    assert_eq!((status, &report["completed"]), (200, &json!(1)), "{report}");
    let after = server.get("/storage/mirror/status").await;
    assert_eq!(
        (&after["pending"], &after["completed"]),
        (&json!(0), &json!(1))
    );
    let rows = server.get("/storage/status").await;
    assert_eq!(rows[0]["mirror_pending"], 0);
}

/// A few silent samples.
fn wav() -> Vec<u8> {
    let mut bytes = b"RIFF\x44\0\0\0WAVEfmt \x10\0\0\0".to_vec();
    bytes.extend([1, 0, 1, 0, 0x40, 0x1F, 0, 0, 0x80, 0x3E, 0, 0, 2, 0, 16, 0]);
    bytes.extend(b"data\x20\0\0\0");
    bytes.extend([0; 32]);
    bytes
}
