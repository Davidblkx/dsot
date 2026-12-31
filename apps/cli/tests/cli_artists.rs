//! Merging and completing artists through the compiled binary.

#![cfg(target_os = "linux")]
#![cfg(test)]

#[cfg(test)]
mod common;
#[allow(dead_code, reason = "shared with the tests of the core")]
#[cfg(test)]
#[path = "../../../crates/core/tests/common/http.rs"]
mod http;

use common::Device;
use http::{MockHttp, Response};
use serde_json::{Value, json};

#[test]
fn duplicates_are_listed_and_merged() {
    let device = Device::new();
    let target = device.id(&["artist", "add", "AC/DC"]);
    let source = device.id(&["artist", "add", "ACDC", "--sort-name", "Acdc"]);
    device.id(&["release-group", "add", "Powerage", "--artist", &source]);
    device.id(&["artist", "add", "Low"]);
    let groups = device.json(&["artist", "duplicates"]);
    assert_eq!(
        (&groups[0]["key"], groups.as_array().unwrap().len()),
        (&json!("acdc"), 1)
    );
    let text = device.text(&["artist", "duplicates"]);
    assert!(text.contains("AC/DC  [0 releases]"), "{text}");

    let error = device.error(&["artist", "merge", &target, &target]);
    assert!(error.contains("cannot be merged into itself"), "{error}");
    device.error(&["artist", "merge", &target]);
    let report = device.json(&["artist", "merge", &target, &source]);
    assert_eq!(
        (&report["merged_count"], &report["aliases_added"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(report["target"]["sort_name"], "Acdc");
    let shown = device.json(&["artist", "show", &target]);
    assert_eq!(shown["release_groups"][0]["title"], "Powerage");
    assert_eq!(
        device.text(&["artist", "duplicates"]).trim(),
        "nothing found"
    );
}

/// Knows two artists called "Low", and one "AC/DC".
fn deezer() -> MockHttp {
    MockHttp::start(|request, _| {
        let artist = |id: u32, name: &str| json!({ "id": id, "name": name });
        Response::json(&match request.target.as_str() {
            "/artist/115" => artist(115, "AC/DC"),
            target if target.contains("q=Low") => {
                json!({ "data": [artist(1, "Low"), artist(2, "Low")] })
            }
            _ => json!({ "data": [artist(116, "AC/DC Tribute"), artist(115, "AC/DC")] }),
        })
    })
}

#[test]
fn artists_are_completed_from_a_catalog() {
    let server = deezer();
    let device = Device::new();
    let run = |args: &[&str]| {
        let mut command = device.command(&[&["--json"], args].concat());
        command.env("DSOT_CATALOG_PROVIDERS", "deezer");
        command.env("DSOT_DEEZER_BASE_URL", &server.url);
        let output = command.output().unwrap();
        let error = String::from_utf8(output.stderr).unwrap();
        let result = serde_json::from_slice::<Value>(&output.stdout);
        result.map_err(|_| error)
    };
    let artist = device.id(&["artist", "add", "ac/dc"]);
    let preview = run(&["artist", "enrich", &artist, "--dry-run"]).unwrap();
    assert_eq!(
        (&preview["dry_run"], &preview["changes"]["name"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(preview["source"]["external_id"], "115");
    assert_eq!(device.json(&["artist", "show", &artist])["name"], "ac/dc");

    let from = [
        "artist",
        "enrich",
        &artist,
        "--from",
        "deezer:115",
        "--overwrite",
    ];
    let result = run(&from).unwrap();
    assert_eq!(result["artist"]["name"], "AC/DC");
    assert_eq!(device.json(&["artist", "show", &artist])["name"], "AC/DC");

    let low = device.id(&["artist", "add", "Low"]);
    let error = run(&["artist", "enrich", &low]).unwrap_err();
    assert!(
        error.contains("--from") && error.contains("deezer:2"),
        "{error}"
    );
}
