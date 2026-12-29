//! A MusicBrainz server on localhost that knows a single release.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

pub const RELEASE: &str = "591f767a-b046-3671-afc7-aaea3804dc49";

pub struct MockMusicBrainz {
    pub url: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl MockMusicBrainz {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                // The client may hang up at any time.
                let _ = answer(stream, &log);
            }
        });
        Self { url, requests }
    }

    /// The first line of every request.
    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn answer(mut stream: TcpStream, log: &Mutex<Vec<String>>) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    while lines
        .next()
        .transpose()?
        .is_some_and(|line| !line.is_empty())
    {}
    log.lock().unwrap().push(request.clone());
    let body = if request.contains(RELEASE) {
        release()
    } else {
        let summary = json!({ "id": RELEASE, "title": "Trust", "score": 100,
            "media": [{ "format": "CD", "track-count": 2 }] });
        json!({ "created": "2026-01-01T00:00:00Z", "count": 1, "offset": 0,
                "releases": [summary] })
    };
    let body = body.to_string();
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\n\
         content-length: {length}\r\n\r\n{body}"
    )
}

fn release() -> Value {
    let credit = json!([{ "name": "Low", "joinphrase": "", "artist": {
        "id": "92ff7bb8-560c-4c4a-a18a-51720e076f23", "name": "Low",
        "sort-name": "Low", "disambiguation": "" } }]);
    let track = |n: u8, title: &str| {
        let id = |kind: u8| format!("{n}{kind}000000-0000-4000-8000-000000000000");
        json!({ "id": id(1), "position": n, "number": n.to_string(), "title": title,
                "length": 100, "recording": { "id": id(2), "title": title, "length": 100,
                                               "artist-credit": credit } })
    };
    json!({
        "id": RELEASE, "title": "Trust", "date": "2002-09-24",
        "artist-credit": credit,
        "release-group": { "id": "a5b39b57-0a8c-3b9f-8a0f-5ec31b1b3b1c", "title": "Trust",
                           "primary-type": "Album" },
        "media": [{ "position": 1, "format": "CD", "track-count": 2,
                    "tracks": [track(1, "Amazing Grace"), track(2, "Canada")] }]
    })
}
