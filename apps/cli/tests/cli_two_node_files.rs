//! A file travels from one device to another and onto a music player, on this
//! machine only (relays and address lookup are disabled).

#![cfg(unix)]
#![cfg(test)]

#[cfg(test)]
mod common;

use std::fs;

use common::background::{Background, pair, serve};
use common::{Device, audio};

#[test]
fn a_track_travels_from_the_desktop_to_the_player() {
    let (desktop, laptop) = (Device::new(), Device::new());
    let usb = desktop.add_volume("usb", "read_only");
    desktop.configure("\n[device]\nname = \"desktop\"\n");
    let player = laptop.add_volume("player", "managed");
    laptop.configure("advertise_to_peers = false\n[device]\nname = \"laptop\"\n");
    let original = usb.join("low/grace.wav");
    audio::write_track(&original, 1, "1", "Amazing Grace");
    audio::write_track(&usb.join("low/canada.wav"), 2, "2", "Canada");
    assert_eq!(desktop.json(&["file", "scan"])["added"], 2);

    // `serve --invite` pairs and stays online.
    let mut server = Background::spawn(&desktop, &["serve", "--invite"]);
    let listening = server.next();
    let addresses = listening["addresses"].as_array().unwrap();
    let mut addresses = addresses.iter().map(|a| a.as_str().unwrap());
    let address = addresses.find(|a| a.starts_with("127.0.0.1:")).unwrap();
    let ticket = server.next()["ticket"].as_str().unwrap().to_string();
    laptop.text(&["device", "pair", &ticket]);

    let files = laptop.json(&["file", "list"]);
    let files = files.as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|file| file["local"] == false));
    let find = |title: &str| {
        let file = files.iter().find(|file| file["title"] == title);
        file.unwrap()["id"].as_str().unwrap()
    };
    let (grace, canada) = (find("Amazing Grace"), find("Canada"));
    let text = laptop.text(&["file", "show", grace]);
    assert!(text.contains("device desktop"), "{text}");

    let from_desktop = ["--peer", "desktop", "--addr", address];
    let pinned = laptop.json(&[&["file", "pin", grace][..], &from_desktop].concat());
    let cached = pinned["path"].as_str().unwrap();
    assert_eq!(fs::read(cached).unwrap(), fs::read(&original).unwrap());
    let fetched = laptop.json(&[&["file", "fetch", canada][..], &from_desktop].concat());
    assert_eq!(fetched["downloaded"], true);
    server.terminate();

    let pruned = laptop.json(&["file", "cache", "prune", "--max-bytes", "0"]);
    assert_eq!(pruned["evicted"], 1);
    assert!(fs::exists(cached).unwrap());
    let report = laptop.json(&["file", "sync-to", "player", "--pinned"]);
    assert_eq!(report["copied"], 1);
    let copy = player.join("Low/Trust/1-01 - Amazing Grace.wav");
    assert_eq!(fs::read(copy).unwrap(), fs::read(&original).unwrap());

    // Failing to go online leaves neither a pin nor a lock behind.
    let offline = laptop.command(&["file", "pin", canada]);
    let mut offline = offline;
    let output = offline
        .env("DSOT_NETWORK_ENABLED", "false")
        .output()
        .unwrap();
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("networking is disabled"), "{error}");
    let pins = laptop.json(&["file", "list", "--pinned"]);
    assert_eq!(pins.as_array().unwrap().len(), 1);
}

#[test]
fn removed_devices_cannot_fetch() {
    let (desktop, laptop) = (Device::new(), Device::new());
    let usb = desktop.add_volume("usb", "read_only");
    audio::write_track(&usb.join("a.wav"), 1, "1", "A");
    desktop.text(&["file", "scan"]);
    desktop.configure("\n[device]\nname = \"desktop\"\n");
    laptop.configure("\n[device]\nname = \"laptop\"\n");
    pair(&desktop, &laptop);
    let id = laptop.json(&["file", "list"])[0]["id"].to_string();
    desktop.text(&["device", "remove", "laptop"]);
    let (server, address) = serve(&desktop);
    let id = id.trim_matches('"');
    let error = laptop.error(&["file", "fetch", id, "--peer", "desktop", "--addr", &address]);
    assert!(error.contains("not paired"), "{error}");
    server.terminate();
}
