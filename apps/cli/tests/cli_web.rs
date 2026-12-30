//! `dsot web install` from files and from a server.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use common::Device;
use sha2::{Digest, Sha256};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn bundle(files: &[(&str, &str)]) -> (Vec<u8>, String) {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        let options = SimpleFileOptions::default();
        writer.start_file(*name, options).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    let hash = Sha256::digest(&bytes);
    let hash = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    (bytes, hash)
}

fn save(device: &Device, bytes: &[u8]) -> String {
    let path: PathBuf = device.path().join("web.zip");
    std::fs::write(&path, bytes).unwrap();
    path.display().to_string()
}

const FILES: &[(&str, &str)] = &[("index.html", "<p>hi"), ("assets/app.js", "run()")];

#[test]
fn a_file_is_verified_and_installed() {
    let device = Device::new();
    let (bytes, hash) = bundle(FILES);
    let zip = save(&device, &bytes);
    assert_eq!(device.json(&["web", "status"])["installed"], false);
    let wrong = "0".repeat(64);
    let error = device.error(&["web", "install", "--file", &zip, "--sha256", &wrong]);
    assert!(error.contains("checksum"), "{error}");
    let web = device.path().join("data/web");
    assert!(!web.exists());

    let hash = hash.to_uppercase();
    let report = device.json(&["web", "install", "--file", &zip, "--sha256", &hash]);
    assert_eq!(report["files"], 2);
    let script = std::fs::read_to_string(web.join("assets/app.js")).unwrap();
    assert_eq!(script, "run()");
    assert_eq!(device.json(&["web", "status"])["installed"], true);

    let (bytes, _) = bundle(&[("index.html", "evil"), ("../evil.txt", "x")]);
    let zip = save(&device, &bytes);
    let error = device.error(&["web", "install", "--file", &zip]);
    assert!(error.contains("unsafe"), "{error}");
    assert!(!device.path().join("data/evil.txt").exists());
    let index = std::fs::read_to_string(web.join("index.html")).unwrap();
    assert_eq!(index, "<p>hi");
}

/// Serves `/web.zip`, and its checksum if there is one.
fn server(bytes: Vec<u8>, checksum: Option<String>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/web.zip", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 1024];
            let length = stream.read(&mut request).unwrap_or(0);
            let request = String::from_utf8_lossy(&request[..length]);
            let (status, body) = match &checksum {
                _ if request.starts_with("GET /web.zip ") => (200, bytes.clone()),
                Some(checksum) => (200, format!("{checksum}  web.zip\n").into_bytes()),
                None => (404, Vec::new()),
            };
            let head = format!(
                "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
                body.len()
            );
            // The client may hang up at any time.
            let _ = stream.write_all(&[head.into_bytes(), body].concat());
        }
    });
    url
}

#[test]
fn downloads_need_a_checksum() {
    let device = Device::new();
    let (bytes, hash) = bundle(FILES);
    let unverified = server(bytes.clone(), None);
    let error = device.error(&["web", "install", "--url", &unverified]);
    assert!(error.contains("--no-verify"), "{error}");
    let wrong = server(bytes.clone(), Some("0".repeat(64)));
    let error = device.error(&["web", "install", "--url", &wrong]);
    assert!(error.contains("nothing was installed"), "{error}");
    assert!(!device.path().join("data/web").exists());

    device.text(&["web", "install", "--url", &unverified, "--no-verify"]);
    let verified = server(bytes, Some(hash));
    device.configure(&format!("[http]\nweb_release_url = \"{verified}\"\n"));
    device.text(&["web", "install"]);
    assert_eq!(device.json(&["web", "status"])["installed"], true);
}
