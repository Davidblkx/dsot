//! Two devices pairing and syncing through the compiled binary, on this
//! machine only (relays and address lookup are disabled).

#![cfg(unix)]
#![cfg(test)]

#[cfg(test)]
mod common;

use common::Device;
use common::background::{Background, pair, serve};

fn assert_same_library(a: &Device, b: &Device) {
    for args in [
        &["artist", "list"][..],
        &["release-group", "list"],
        &["inbox", "list", "--status", "all"],
    ] {
        assert_eq!(a.json(args), b.json(args), "{args:?}");
    }
}

#[test]
fn two_devices_pair_sync_and_part_ways() {
    let (desktop, laptop) = (Device::new(), Device::new());
    desktop.text(&["init", "--name", "desktop"]);
    laptop.text(&["init", "--name", "laptop"]);
    let artist = desktop.id(&["artist", "add", "Kraftwerk"]);
    let doomed = desktop.id(&["artist", "add", "Typo"]);
    desktop.id(&["inbox", "add", "buy the box set"]);

    pair(&desktop, &laptop);
    assert_same_library(&desktop, &laptop);

    // Concurrent offline edits on both sides.
    laptop.text(&["artist", "update", &artist, "--sort-name", "Kraftwerk!"]);
    laptop.text(&["release-group", "add", "Autobahn", "--artist", &artist]);
    laptop.text(&["artist", "delete", &doomed]);
    desktop.text(&[
        "artist",
        "update",
        &artist,
        "--disambiguation",
        "German band",
    ]);
    desktop.text(&["inbox", "add", "second note"]);

    let (mut server, address) = serve(&desktop);
    let locked = desktop.error(&["artist", "list"]);
    assert!(locked.contains("another DSOT process"), "{locked}");
    let report = laptop.json(&["sync", "desktop", "--addr", &address]);
    assert_eq!(report["converged"], true);
    assert_eq!(server.next()["event"], "sync_completed");
    server.terminate();

    // The lock is free again right away.
    assert_same_library(&desktop, &laptop);
    let merged = laptop.json(&["artist", "list"]);
    assert_eq!(merged.as_array().unwrap().len(), 1);
    assert_eq!(merged[0]["sort_name"], "Kraftwerk!");
    assert_eq!(merged[0]["disambiguation"], "German band");

    let devices = laptop.json(&["device", "list"]);
    assert_eq!(devices.as_array().unwrap().len(), 1);
    assert!(devices[0]["last_seen_ms"].is_i64());

    desktop.text(&["device", "remove", "laptop"]);
    let (server, address) = serve(&desktop);
    let rejected = laptop.error(&["sync", "desktop", "--addr", &address]);
    assert!(rejected.contains("not paired"), "{rejected}");
    server.terminate();
}

#[test]
fn a_library_is_replaced_with_the_same_ticket() {
    let (desktop, laptop) = (Device::new(), Device::new());
    desktop.text(&["artist", "add", "Kraftwerk"]);
    laptop.text(&["artist", "add", "Can"]);
    let mut invite = Background::spawn(&desktop, &["device", "invite", "--timeout-secs", "60"]);
    let ticket = invite.next()["ticket"].as_str().unwrap().to_string();
    let refused = laptop.error(&["device", "pair", &ticket]);
    assert!(refused.contains("1 artists") && refused.contains("--replace"));
    assert_eq!(laptop.json(&["artist", "list"])[0]["name"], "Can");
    laptop.json(&["device", "pair", &ticket, "--replace"]);
    invite.next();
    invite.wait();
    assert_same_library(&desktop, &laptop);
}

#[test]
fn network_commands_explain_missing_prerequisites() {
    let device = Device::new();
    assert!(device.error(&["sync"]).contains("no paired devices"));
    assert!(
        device
            .error(&["device", "pair", "junk"])
            .contains("invalid pairing ticket")
    );
    let output = device
        .command(&["serve"])
        .env("DSOT_NETWORK_ENABLED", "false")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let expired = device.text(&["device", "invite", "--timeout-secs", "1"]);
    assert!(expired.contains("expired"), "{expired}");
}
