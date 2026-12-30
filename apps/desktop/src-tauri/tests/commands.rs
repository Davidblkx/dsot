//! Calls the commands like the interface does, without a window.

#![cfg(test)]

use std::collections::BTreeSet;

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

struct Desktop {
    dir: TempDir,
    window: WebviewWindow<MockRuntime>,
    _app: tauri::App<MockRuntime>,
}

impl Desktop {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name).display().to_string();
        let text = format!(
            "# mine\ndata_dir = '{}'\n[device]\nname = \"laptop\"\n[network]\nenabled = false\n\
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
        let app = mock_builder()
            .manage(DesktopState::new(sources))
            .invoke_handler(handler())
            .build(mock_context(noop_assets()))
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
