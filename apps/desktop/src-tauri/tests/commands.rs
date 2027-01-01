//! Calls the commands like the interface does, without a window.

#![cfg(test)]

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use dsot_core::config::ConfigLoadOptions;
use dsot_desktop::{DesktopState, handler};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;

#[allow(dead_code, reason = "shared with the tests of the core")]
#[path = "../../../../crates/core/tests/common/audio.rs"]
mod audio;

struct Desktop {
    dir: TempDir,
    window: WebviewWindow<MockRuntime>,
    _app: tauri::App<MockRuntime>,
}

impl Desktop {
    fn new() -> Self {
        Self::with_updates_from("http://127.0.0.1:9/latest.json")
    }

    /// Can reach others on this machine.
    fn online() -> Self {
        Self::configured("http://127.0.0.1:9/latest.json", "relay_enabled = false")
    }

    fn with_updates_from(endpoint: &str) -> Self {
        Self::configured(endpoint, "enabled = false")
    }

    fn configured(endpoint: &str, network: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name).display().to_string();
        let text = format!(
            "# mine\ndata_dir = '{}'\n[device]\nname = \"laptop\"\n[network]\n{network}\n\
             [storage.local.default]\npath = '{}'\n",
            path("data"),
            path("music")
        );
        std::fs::create_dir(dir.path().join("music")).unwrap();
        std::fs::write(path("config.toml"), text).unwrap();
        let sources = ConfigLoadOptions {
            config_path: Some(path("config.toml").into()),
            ..Default::default()
        };
        let mut context = mock_context(noop_assets());
        let updater = json!({ "pubkey": "", "endpoints": [endpoint] });
        let plugins = &mut context.config_mut().plugins.0;
        plugins.insert("updater".into(), updater);
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .manage(DesktopState::new(sources))
            .invoke_handler(handler())
            .build(context)
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default());
        let window = window.build().unwrap();
        Self {
            dir,
            window,
            _app: app,
        }
    }

    fn call(&self, command: &str, args: Value) -> Result<Value, Value> {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        get_ipc_response(&self.window, request).map(|body| body.deserialize().unwrap())
    }

    fn ok(&self, command: &str, args: Value) -> Value {
        let result = self.call(command, args);
        result.unwrap_or_else(|error| panic!("{command}: {error}"))
    }
}

#[test]
fn the_interface_and_the_app_have_the_same_commands() {
    let client = include_str!("../../../web/src/lib/client/tauri.ts");
    let called: BTreeSet<_> = client
        .split("call<")
        .skip(1)
        .filter_map(|rest| rest.split_once("('")?.1.split_once('\''))
        .map(|(name, _)| name)
        .collect();
    let handled: BTreeSet<_> = include_str!("../src/lib.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("commands::")?.strip_suffix(','))
        .filter_map(|path| Some(path.split_once("::")?.1))
        .collect();
    assert!(called.len() > 40, "{called:?}");
    assert_eq!(called, handled);
}

#[test]
fn albums_composers_and_editions_are_managed() {
    let desktop = Desktop::new();
    let create =
        |command: &str, input: Value| desktop.ok(command, json!({ "input": input }))["id"].clone();
    let artist = create("create_artist", json!({ "name": "Low" }));
    let album = json!({ "artist_id": artist, "title": "Trust" });
    let album = create("create_release_group", album);
    let release = json!({ "release_group_id": album, "title": "Trust" });
    let release = create("create_release", release);
    let patch = json!({ "first_release_year": 2002, "default_release_id": release });
    desktop.ok(
        "update_release_group",
        json!({ "id": album, "patch": patch }),
    );
    let albums = desktop.ok("list_albums", json!({}));
    assert_eq!(albums[0]["effective_year"], 2002);
    assert_eq!(albums[0]["default_release_id"], release);

    let guest = create("create_artist", json!({ "name": "Guest" }));
    let link = json!({ "id": album, "artistId": guest });
    let added = desktop.ok("add_album_contributor", link.clone());
    assert_eq!(added[0]["id"], guest);
    assert_eq!(desktop.ok("remove_album_contributor", link), json!([]));

    let composer = create("create_composer", json!({ "name": "Satie" }));
    let patch = json!({ "id": composer, "patch": { "sort_name": "Satie, Erik" } });
    desktop.ok("update_composer", patch);
    let link = json!({ "id": album, "composerIds": [composer] });
    desktop.ok("set_album_composers", link);
    let listed = desktop.ok("list_composers", json!({}));
    assert_eq!(listed[0]["album_count"], 1);
    let shown = desktop.ok("get_composer", json!({ "id": composer }));
    assert_eq!(shown["albums"][0]["id"], album);
    desktop.ok("delete_composer", json!({ "id": composer }));

    let chosen = json!({ "id": release, "provider": "bogus", "externalId": "1" });
    desktop.call("preview_virtual_edition", chosen).unwrap_err();
    let request = json!({ "title": "Trust", "release_date": "2002", "set_as_default": true,
        "tracks": [{ "disc_number": 1, "position": 1, "title": "Canada" }] });
    let request = json!({ "id": release, "request": request });
    let edition = desktop.ok("create_virtual_edition", request);
    assert_eq!(edition["derived_from"]["id"], release);
    // Nothing is asked for an edition that cannot have others.
    let unknown = desktop.call("edition_candidates", json!({ "id": artist }));
    assert_eq!(unknown.unwrap_err()["status"], 404);
}

#[test]
fn the_library_is_managed() {
    let desktop = Desktop::new();
    let health = desktop.ok("health", json!({}));
    assert_eq!(health["mode"], "desktop");
    assert_eq!(health["device_name"], "laptop");
    assert_eq!(health["authenticated"], true);

    let artist = desktop.ok("create_artist", json!({ "input": { "name": "Low" } }));
    let id = &artist["id"];
    let patch = json!({ "id": id, "patch": { "sort_name": "Low" } });
    assert_eq!(desktop.ok("update_artist", patch)["sort_name"], "Low");
    assert_eq!(
        desktop.ok("list_releases", json!({ "filter": { "artist": id } })),
        json!([])
    );
    assert_eq!(desktop.ok("list_release_groups", json!({})), json!([]));
    let found = desktop.ok("search", json!({ "q": "low" }));
    assert_eq!(found["artists"][0]["id"], *id);

    let note = json!({ "kind": "note", "content": "x" });
    let note = desktop.ok("create_inbox_item", note)["id"].clone();
    let resolve = json!({ "id": note, "targetId": id });
    assert_eq!(
        desktop.ok("resolve_inbox_item", resolve)["status"],
        "resolved"
    );
    assert_eq!(
        desktop.ok("list_inbox", json!({ "status": "pending" })),
        json!([])
    );

    desktop.ok("delete_artist", json!({ "id": id }));
    let error = desktop.call("get_artist", json!({ "id": id })).unwrap_err();
    assert_eq!(
        (&error["status"], &error["code"]),
        (&json!(404), &json!("not_found"))
    );
}

#[test]
fn storages_devices_and_configuration() {
    let desktop = Desktop::new();
    let storages = desktop.ok("storage_status", json!({}));
    assert_eq!(storages[0]["health"]["status"], "available");
    desktop.ok("storage_scan", json!({ "request": {} }));
    let request = json!({ "volume": "default", "dry_run": true });
    desktop.ok("storage_organize", json!({ "request": request }));
    assert_eq!(desktop.ok("list_files", json!({ "filter": {} })), json!([]));
    assert_eq!(desktop.ok("cache_prune", json!({}))["evicted"], 0);
    assert_eq!(
        desktop.ok("cache_prune", json!({ "maxBytes": 1 }))["evicted"],
        0
    );
    assert_eq!(
        desktop.ok("list_devices", json!({}))["this"]["online"],
        false
    );
    let error = desktop.call("create_invite", json!({})).unwrap_err();
    assert_eq!(error["status"], 503);

    let patch = json!({ "patch": { "device": { "name": "attic" } } });
    assert_eq!(desktop.ok("patch_config", patch)["restart_required"], true);
    let config = desktop.ok("get_config", json!({}));
    assert_eq!(config["config"]["device"]["name"], "attic");
    let text = std::fs::read_to_string(desktop.dir.path().join("config.toml")).unwrap();
    assert!(text.starts_with("# mine\n"));
}

#[test]
fn shared_settings_are_kept_in_the_library() {
    let desktop = Desktop::new();
    let path = desktop.dir.path().join("config.toml");
    let before = std::fs::read_to_string(&path).unwrap();
    let patch = json!({
        "catalog": { "discogs": { "token": "s3cret" } }, "playback": { "queue_max_saved": 7 },
    });
    let change = desktop.ok("patch_config", json!({ "patch": patch }));
    assert_eq!(change["restart_required"], false);
    let view = desktop.ok("get_config", json!({}));
    let keys = json!(["playback.queue_max_saved", "catalog.discogs.token"]);
    assert_eq!(view["synced_keys"], keys);
    assert_eq!(view["env_overridden_keys"], json!([]));
    assert_eq!(view["config"]["playback"]["queue_max_saved"], 7);
    assert_eq!(view["config"]["catalog"]["discogs"]["token"], "***");
    assert!(!format!("{change}{view}").contains("s3cret"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn dangling_files_are_deleted_on_request() {
    let desktop = Desktop::new();
    let file = desktop.dir.path().join("music/a.mp3");
    std::fs::write(&file, "audio").unwrap();
    let found = desktop.ok("find_dangling_files", json!({}));
    assert_eq!(found["total_bytes"], 5);
    let files = json!([{ "volume": "default", "relative_path": "a.mp3" }]);
    let deleted = desktop.ok("delete_dangling_files", json!({ "files": files }));
    assert_eq!(deleted["deleted_count"], 1);
    assert!(!file.exists());
}

#[test]
fn storages_are_mirrored_on_request() {
    let desktop = Desktop::new();
    let error = desktop.call("mirror_now", json!({})).unwrap_err();
    assert_eq!(error["status"], 400);
    let report = desktop.ok("mirror_now", json!({ "volume": "default" }));
    assert_eq!(report["completed"], 0);
    let patch = json!({ "storage": { "local": { "default": { "auto_mirror": true } } } });
    desktop.ok("patch_config", json!({ "patch": patch }));
    let status = desktop.ok("mirror_status", json!({}));
    assert_eq!(status["enabled_volumes"], json!(["default"]));
    assert_eq!(status["active"], false);
}

#[test]
fn a_library_is_not_replaced_without_asking() {
    let host = Desktop::online();
    let joiner = Desktop::online();
    joiner.ok("create_artist", json!({ "input": { "name": "Low" } }));
    let ticket = host.ok("create_invite", json!({}));
    let pair = |replace: bool| {
        joiner.call(
            "pair_device",
            json!({ "ticket": ticket, "replace": replace }),
        )
    };
    let error = pair(false).unwrap_err();
    assert_eq!(error["status"], 409);
    assert_eq!(error["code"], "library_not_empty");
    assert_eq!(error["details"]["artists"], 1);
    assert_eq!(pair(true).unwrap()["sync"]["error"], Value::Null);
    assert_eq!(joiner.ok("list_artists", json!({})), json!([]));
    assert_eq!(joiner.ok("sync_now", json!({}))["peers_synced"], 1);
}

#[test]
fn issues_need_a_token() {
    let desktop = Desktop::new();
    let status = desktop.ok("github_status", json!({}));
    assert_eq!(status["configured"], false);
    assert_eq!(status["repo"], "Davidblkx/dsot");
    let request = json!({
        "title": "It broke",
        "description": "",
        "kind": "bug",
        "context": { "platform": "desktop", "screen": "/", "viewport": "1x1", "client_info": "x" },
        "attach_logs": false,
    });
    let error = desktop.call("create_github_issue", json!({ "request": request }));
    let error = error.unwrap_err();
    assert_eq!(error["status"], 400);
    assert!(error["message"].as_str().unwrap().contains("github.token"));
}

/// Answers one request with this manifest.
fn serve_manifest(manifest: Value) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/latest.json", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = BufReader::new(stream.try_clone().unwrap()).lines();
        while request.next().is_some_and(|line| !line.unwrap().is_empty()) {}
        let body = manifest.to_string();
        let length = body.len();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
        )
        .unwrap();
    });
    url
}

fn manifest(version: &str) -> Value {
    let file = json!({ "url": "https://example.org/dsot", "signature": "x" });
    json!({
        "version": version,
        "notes": "Better",
        "pub_date": "2026-12-30T15:00:00Z",
        "platforms": {
            "linux-x86_64": file,
            "linux-aarch64": file,
            "darwin-aarch64": file,
            "windows-x86_64": file,
        },
    })
}

#[test]
fn a_new_version_is_found() {
    let desktop = Desktop::with_updates_from(&serve_manifest(manifest("99.0.0")));
    let info = desktop.ok("check_for_update", json!({}));
    assert_eq!(info["available"], true);
    assert_eq!(info["version"], "99.0.0");
    assert_eq!(info["notes"], "Better");
    assert_eq!(info["pub_date"], "2026-12-30T15:00:00Z");
    let page = "https://github.com/Davidblkx/dsot/releases/tag/v99.0.0";
    assert_eq!(info["release_url"], page);
    assert_eq!(info["can_install_in_place"], !cfg!(target_os = "linux"));
}

#[test]
fn older_versions_are_no_updates() {
    let desktop = Desktop::with_updates_from(&serve_manifest(manifest("0.0.1")));
    let info = desktop.ok("check_for_update", json!({}));
    assert_eq!(info["available"], false);
    assert_eq!(info["version"], Value::Null);
    assert_eq!(info["release_url"], Value::Null);
    assert!(info["current_version"].is_string());
}

#[test]
fn updates_need_a_connection() {
    let error = Desktop::new().call("check_for_update", json!({}));
    let error = error.unwrap_err();
    assert_eq!(error["status"], 502);
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("no answer from GitHub"), "{message}");
}

#[test]
#[cfg(target_os = "linux")]
fn packages_do_not_update_themselves() {
    let desktop = Desktop::new();
    let error = desktop.call("install_update", json!({})).unwrap_err();
    assert_eq!(error["status"], 400);
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("Download the new version"), "{message}");
}

#[test]
fn a_library_in_use_can_be_opened_later() {
    let desktop = Desktop::new();
    let sources = ConfigLoadOptions {
        config_path: Some(desktop.dir.path().join("config.toml")),
        ..Default::default()
    };
    let other = dsot_core::app::App::open(sources).unwrap();
    let error = desktop.call("health", json!({})).unwrap_err();
    assert_eq!(error["status"], 503);
    assert!(error["message"].as_str().unwrap().contains("dsot serve"));
    drop(other);
    assert_eq!(desktop.ok("health", json!({}))["status"], "ok");
}

#[test]
fn artists_are_merged_and_completed() {
    let desktop = Desktop::new();
    let artist = |name: &str| {
        let artist = desktop.ok("create_artist", json!({ "input": { "name": name } }));
        artist["id"].clone()
    };
    let (target, source) = (artist("AC/DC"), artist("ACDC"));
    let artists = desktop.ok("list_artists", json!({}));
    assert_eq!(
        (&artists[0]["name"], &artists[0]["release_count"]),
        (&json!("AC/DC"), &json!(0))
    );
    let groups = desktop.ok("duplicate_artist_groups", json!({}));
    assert_eq!(groups[0]["artists"].as_array().unwrap().len(), 2);
    let request = json!({ "request": { "target_id": target, "source_ids": [source] } });
    let report = desktop.ok("merge_artists", request);
    assert_eq!(report["aliases_added"], 1);
    let request = json!({ "id": target, "request": { "sort_name": "ACDC" } });
    let report = desktop.ok("enrich_artist", request);
    assert_eq!(report["artist"]["sort_name"], "ACDC");

    // Both fail before they would ask anybody.
    let blank = desktop.call(
        "search_catalog_artists",
        json!({ "query": { "query": " " } }),
    );
    assert_eq!(blank.unwrap_err()["code"], "invalid_input");
    let blank = json!({ "provider": "deezer", "externalId": "" });
    let blank = desktop.call("lookup_catalog_artist", blank);
    assert_eq!(blank.unwrap_err()["code"], "invalid_input");
}

#[test]
fn work_shows_up_as_a_task() {
    let desktop = Desktop::new();
    desktop.ok("storage_scan", json!({ "request": {} }));
    let tasks = desktop.ok("list_tasks", json!({}));
    assert_eq!(
        (&tasks[0]["kind"], &tasks[0]["status"]),
        (&json!("scan"), &json!("completed"))
    );
    let cancelled = desktop.ok("cancel_task", json!({ "id": tasks[0]["id"] }));
    assert_eq!(cancelled, json!(false));
    assert_eq!(desktop.ok("clear_finished_tasks", json!({})), json!(1));
    assert_eq!(desktop.ok("list_tasks", json!({})), json!([]));
}

/// No sound is made, also on computers that could.
#[test]
fn playback_is_controlled_by_commands() {
    let desktop = Desktop::new();
    let state = desktop.ok("playback_state", json!({}));
    assert_eq!(
        (&state["status"], &state["volume"]),
        (&json!("idle"), &json!(1.0))
    );
    let state = desktop.ok("playback_set_volume", json!({ "volume": 0.5 }));
    assert_eq!(state["volume"], 0.5);
    let state = desktop.ok("playback_set_muted", json!({ "muted": true }));
    assert_eq!(
        (&state["muted"], &state["volume"]),
        (&json!(true), &json!(0.5))
    );
    for command in ["playback_pause", "playback_resume", "playback_stop"] {
        assert_eq!(desktop.ok(command, json!({}))["status"], "idle");
    }
    let error = desktop.call("playback_seek", json!({ "positionMs": 5 }));
    assert_eq!(error.unwrap_err()["message"], "nothing is playing");

    // A header without audio.
    std::fs::write(desktop.dir.path().join("music/a.flac"), audio::flac(1)).unwrap();
    desktop.ok("storage_scan", json!({ "request": {} }));
    let id = desktop.ok("list_files", json!({ "filter": {} }))[0]["id"].clone();
    let state = desktop.ok("playback_play", json!({ "assetId": id }));
    assert_eq!(state["status"], "error");
    assert_eq!(state["track"]["title"], "a.flac");
    let problem = state["error"].as_str().unwrap();
    assert!(problem.contains("cannot play this flac file"), "{problem}");
    assert_eq!(desktop.ok("playback_stop", json!({}))["error"], Value::Null);

    let recording = json!({ "input": { "title": "Canada" } });
    let id = desktop.ok("create_recording", recording)["id"].clone();
    let state = desktop.ok("playback_play_recording", json!({ "recordingId": id }));
    assert_eq!(state["status"], "error");
    let problem = state["error"].as_str().unwrap();
    assert!(problem.contains("no audio file of \"Canada\""), "{problem}");
    assert_eq!(state["muted"], true);
}

#[test]
fn playlists_and_queues_are_managed_by_commands() {
    let desktop = Desktop::new();
    let ids = ["A", "B"].map(|title| {
        let input = json!({ "input": { "title": title } });
        desktop.ok("create_recording", input)["id"].clone()
    });
    let input = json!({ "input": { "name": "Mix", "recording_ids": [ids[0]] } });
    let playlist = desktop.ok("create_playlist", input)["id"].clone();
    let add = json!({ "id": playlist, "recordingIds": [ids[1]] });
    let added = desktop.ok("add_to_playlist", add);
    assert_eq!(added["items"][1]["title"], "B");
    let item = &added["items"][1]["id"];
    let to_start = json!({ "id": playlist, "itemId": item, "newIndex": 0 });
    let moved = desktop.ok("reorder_playlist_item", to_start);
    assert_eq!(moved["items"][0]["title"], "B");
    let patch = json!({ "id": playlist, "patch": { "name": "Mixed" } });
    assert_eq!(desktop.ok("update_playlist", patch)["name"], "Mixed");
    let copy = desktop.ok("duplicate_playlist", json!({ "id": playlist }));
    assert_eq!(copy["name"], "Mixed (copy)");
    desktop.ok("delete_playlist", json!({ "id": copy["id"] }));
    assert_eq!(desktop.ok("list_playlists", json!({}))[0]["track_count"], 2);

    assert_eq!(desktop.ok("active_queue", json!({})), Value::Null);
    assert_eq!(desktop.ok("playback_next", json!({}))["status"], "idle");
    let request = json!({ "request": { "playlist_id": playlist } });
    let queue = desktop.ok("start_queue", request);
    let id = &queue["id"];
    let more = json!({ "recordingIds": [ids[1]], "next": true });
    let queue = desktop.ok("enqueue", more);
    assert_eq!(queue["items"].as_array().unwrap().len(), 3);
    let looped = desktop.ok("set_queue_loop", json!({ "id": id, "mode": "track" }));
    assert_eq!(looped["loop_mode"], "track");
    desktop.ok("shuffle_queue", json!({ "id": id }));
    let step = json!({ "id": id, "step": { "ended": true } });
    assert_eq!(desktop.ok("next_queue_item", step), Value::Null, "no files");
    let play = json!({ "queueId": id, "itemId": queue["items"][2]["id"] });
    let state = desktop.ok("playback_play_queue_item", play);
    assert_eq!(
        (&state["status"], &state["queue_id"]),
        (&json!("error"), id)
    );
    let active = desktop.ok("active_queue", json!({}));
    assert_eq!(active["active_item_id"], state["queue_item_id"]);
    let sync = json!({ "id": id, "playlistId": playlist });
    assert_eq!(
        desktop.ok("sync_queue_to_playlist", sync)["source_playlist_id"],
        playlist
    );
    desktop.ok(
        "save_queue_as_playlist",
        json!({ "id": id, "name": "Saved" }),
    );
    assert_eq!(
        desktop.ok("list_queues", json!({}))[0]["is_active_here"],
        true
    );
    desktop.ok("delete_queue", json!({ "id": id }));
    assert_eq!(desktop.ok("list_queues", json!({})), json!([]));
}
