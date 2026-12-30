//! `dsot serve --http` with real connections.

#![cfg(unix)]
#![cfg(test)]

#[cfg(test)]
mod common;

use std::io::Write;
use std::process::Stdio;

use common::Device;
use common::background::Background;
use serde_json::{Value, json};

const PASSWORD: &str = "correct horse";

/// Start a server on a free port and return its URL.
fn serve(device: &Device, args: &[&str]) -> (Background, Value) {
    let args = [&["serve", "--bind", "127.0.0.1:0"], args].concat();
    let mut server = Background::spawn(device, &args);
    loop {
        let event = server.next();
        if event["event"] == "http" {
            return (server, event);
        }
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}

async fn status(request: reqwest::RequestBuilder) -> u16 {
    request.send().await.unwrap().status().as_u16()
}

async fn json(request: reqwest::RequestBuilder) -> Value {
    let response = request.send().await.unwrap();
    assert!(response.status().is_success(), "{response:?}");
    serde_json::from_slice(&response.bytes().await.unwrap()).unwrap()
}

fn set_password(device: &Device, password: &str) -> bool {
    let mut child = device
        .command(&["http", "set-password", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{password}").unwrap();
    drop(stdin);
    child.wait().unwrap().success()
}

#[tokio::test]
async fn a_server_is_set_up_used_and_stopped() {
    let device = Device::new();
    device.configure("# mine\n[device]\nname = \"nas\"\n");
    let (server, started) = serve(&device, &[]);
    assert_eq!(started["setup_required"], true);
    let api = format!("{}/api/v1", started["url"].as_str().unwrap());
    let client = client();
    let get = |path: &str| client.get(format!("{api}{path}"));
    let health = json(get("/health")).await;
    assert_eq!(
        (&health["device_name"], &health["setup_required"]),
        (&json!("nas"), &json!(true))
    );
    assert_eq!(status(get("/devices")).await, 401);

    // The command line works while the server runs.
    let token = device.json(&["http", "token", "create", "test"]);
    let token = token["token"].as_str().unwrap().to_string();
    let devices = json(get("/devices").bearer_auth(&token)).await;
    assert_eq!(devices["this"]["online"], true);
    let patch = client
        .patch(format!("{api}/config"))
        .bearer_auth(&token)
        .header("content-type", "application/json")
        .body(json!({ "log": { "level": "warn" } }).to_string());
    assert_eq!(json(patch).await["restart_required"], true);
    let text = std::fs::read_to_string(device.config_path()).unwrap();
    assert!(text.contains("# mine") && text.contains("level = \"warn\""));
    let invite = client.post(format!("{api}/devices/invite"));
    let ticket = json(invite.bearer_auth(&token)).await;
    assert!(ticket["ticket"].as_str().unwrap().len() > 50);

    device.text(&["http", "token", "revoke", "test"]);
    assert_eq!(status(get("/devices").bearer_auth(&token)).await, 401);
    let page = client.get(started["url"].as_str().unwrap());
    let page = page.send().await.unwrap().text().await.unwrap();
    assert!(page.contains("dsot web install"));
    server.terminate();
}

#[tokio::test]
async fn passwords_come_from_the_command_line() {
    let device = Device::new();
    device.configure("[network]\nenabled = false\n[http]\nenabled = true\n");
    assert!(!set_password(&device, "short"));
    assert!(set_password(&device, PASSWORD));
    // HTTP also works without a connection to other devices.
    let (server, started) = serve(&device, &[]);
    assert_eq!(started["setup_required"], false);
    let login = async |password: &str| {
        let url = format!("{}/api/v1/auth/login", started["url"].as_str().unwrap());
        let body = json!({ "password": password }).to_string();
        let request = client()
            .post(url)
            .header("content-type", "application/json");
        status(request.body(body)).await
    };
    assert_eq!(login(PASSWORD).await, 200);
    assert!(set_password(&device, "another one"));
    assert_eq!(login(PASSWORD).await, 401);
    assert_eq!(login("another one").await, 200);
    server.terminate();
    assert!(!device.path().join("data/dsot.db").is_dir());
    let database = std::fs::read(device.path().join("data/dsot.db")).unwrap();
    let hash = b"$argon2id$";
    assert!(!database.windows(hash.len()).any(|bytes| bytes == hash));
}

#[test]
fn everybody_is_only_let_in_on_purpose() {
    let device = Device::new();
    device.configure("[network]\nenabled = false\n[http]\nauth_required = false\n");
    let error = device.error(&["serve", "--http", "--bind", "0.0.0.0:0"]);
    assert!(error.contains("--allow-insecure-no-auth"), "{error}");
    assert!(!device.path().join("data").exists());
    let args = ["serve", "--bind", "0.0.0.0:0", "--allow-insecure-no-auth"];
    let mut server = Background::spawn(&device, &args);
    assert_eq!(server.next()["event"], "http");
    server.terminate();
}

#[test]
fn api_tokens_are_listed_and_revoked() {
    let device = Device::new();
    let token = device.text(&["http", "token", "create", "backup"]);
    assert!(token.starts_with("dsot_tok_"));
    device.error(&["http", "token", "create", "backup"]);
    let listed = device.json(&["http", "token", "list"]);
    assert_eq!(listed[0]["name"], "backup");
    assert!(!listed.to_string().contains("hash"));
    device.text(&["http", "token", "revoke", listed[0]["id"].as_str().unwrap()]);
    device.error(&["http", "token", "revoke", "backup"]);
    assert_eq!(device.json(&["http", "token", "list"]), json!([]));
}
