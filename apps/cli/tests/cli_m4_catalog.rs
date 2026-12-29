//! Several online catalogs, each played by a local server.

#![cfg(target_os = "linux")]
#![cfg(test)]

#[cfg(test)]
mod common;
#[allow(dead_code, reason = "shared with the tests of the core")]
#[cfg(test)]
#[path = "../../../crates/core/tests/common/http.rs"]
mod http;
#[allow(dead_code, reason = "shared with the tests of Milestone 3")]
#[cfg(test)]
#[path = "common/musicbrainz.rs"]
mod musicbrainz;

use common::{Device, audio};
use http::{MockHttp, Response};
use musicbrainz::{MockMusicBrainz, RELEASE};
use serde_json::{Value, json};

const TOKEN: &str = "t0ken-of-the-user";

/// Runs commands that see the given catalogs only.
struct Setup {
    device: Device,
    env: Vec<(&'static str, String)>,
}

impl Setup {
    fn new(env: &[(&'static str, &str)]) -> Self {
        let device = Device::new();
        device.add_volume("music", "managed");
        let env = env.iter().map(|(name, value)| (*name, value.to_string()));
        Self {
            device,
            env: env.collect(),
        }
    }

    /// Whether it worked, and what it printed.
    fn run(&self, args: &[&str]) -> (bool, String) {
        let mut command = self.device.command(args);
        command.envs(self.env.iter().map(|(name, value)| (name, value)));
        let output = command.output().unwrap();
        let text = [output.stdout, output.stderr].concat();
        let text = String::from_utf8(text).unwrap();
        assert!(!text.contains(TOKEN), "{text}");
        (output.status.success(), text)
    }

    fn text(&self, args: &[&str]) -> String {
        let (is_ok, text) = self.run(args);
        assert!(is_ok, "{args:?}: {text}");
        text
    }

    fn error(&self, args: &[&str]) -> String {
        let (is_ok, text) = self.run(args);
        assert!(!is_ok, "{args:?}: {text}");
        text
    }

    fn json(&self, args: &[&str]) -> Value {
        let text = self.text(&[&["--json"], args].concat());
        serde_json::from_str(&text).unwrap()
    }

    fn count(&self, kind: &str) -> usize {
        self.json(&[kind, "list"]).as_array().unwrap().len()
    }

    /// A folder with two tracks of "Trust" by Low.
    fn album(&self) -> String {
        let dir = self.device.path().join("downloads");
        audio::write_track(&dir.join("a.wav"), 1, "1", "Amazing Grace");
        audio::write_track(&dir.join("b.wav"), 2, "2", "Canada");
        dir.display().to_string()
    }
}

/// Knows one album with these tracks.
fn deezer(titles: &'static [&str]) -> MockHttp {
    MockHttp::start(move |request, _| {
        let artist = json!({ "id": 66, "name": "Low" });
        let mut album = json!({ "id": 302127, "title": "Trust", "nb_tracks": titles.len(),
            "release_date": "2002-09-24", "record_type": "album", "artist": artist });
        let tracks = (1..).zip(titles).map(|(n, title)| {
            json!({ "id": n, "title": title, "duration": 0, "disk_number": 1,
                    "track_position": n, "artist": artist })
        });
        let tracks: Vec<_> = tracks.collect();
        Response::json(&match request.target.as_str() {
            "/album/302127" => {
                album["tracks"] = json!({ "data": tracks });
                album
            }
            target if target.starts_with("/search/album?") => json!({ "data": [album] }),
            _ => json!({ "error": { "code": 800, "message": "no data" } }),
        })
    })
}

/// Finds nothing, but has the album when asked for it.
fn discogs() -> MockHttp {
    MockHttp::start(|request, _| {
        let authorization = format!("authorization: Discogs token={TOKEN}");
        if !request.headers.contains(&authorization) {
            return Response::status(401, &json!({}));
        }
        if request.target.starts_with("/database/search?") {
            return Response::json(&json!({ "results": [] }));
        }
        let track = |position: &str, title: &str| json!({ "position": position, "type_": "track", "title": title, "duration": "" });
        Response::json(&json!({ "id": 249504, "title": "Trust", "year": 2002,
            "artists": [{ "id": 66852, "name": "Low (2)" }],
            "formats": [{ "name": "Vinyl" }],
            "tracklist": [track("A1", "Amazing Grace"), track("B1", "Canada")] }))
    })
}

#[test]
fn catalogs_are_listed_searched_and_imported_from() {
    let server = deezer(&["Amazing Grace", "Canada"]);
    let setup = Setup::new(&[("DSOT_DEEZER_BASE_URL", &server.url)]);
    let status = setup.json(&["catalog", "providers"]);
    let names: Vec<_> = status
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["name"])
        .collect();
    assert_eq!(names, ["deezer", "musicbrainz", "discogs"]);
    assert_eq!(
        (&status[0]["available"], &status[2]["available"]),
        (&json!(true), &json!(false))
    );
    let text = setup.text(&["catalog", "providers"]);
    assert!(text.contains("discogs: unavailable (") && text.contains("DSOT_DISCOGS_TOKEN"));

    let text = setup.text(&["catalog", "search", "trust", "--artist", "low"]);
    assert_eq!(text, "deezer:302127  Low - Trust (2002-09-24, 2 tracks)\n");
    let found = setup.json(&["catalog", "search", "trust", "--provider", "deezer"]);
    assert_eq!(
        (&found[0]["provider"], &found[0]["external_id"]),
        (&json!("deezer"), &json!("302127"))
    );

    let text = setup.text(&["catalog", "import", "deezer:302127"]);
    assert!(
        text.contains("imported Low - Trust (2 tracks) from deezer:302127"),
        "{text}"
    );
    let before = setup.json(&["release", "list"]);
    let again = setup.json(&["catalog", "import", "302127", "--provider", "deezer"]);
    assert_eq!(again["release"]["id"], before[0]["id"]);
    assert_eq!(
        (&again["provider"], &again["track_count"]),
        (&json!("deezer"), &json!(2))
    );
    for (kind, count) in [("artist", 1), ("release", 1), ("recording", 2)] {
        assert_eq!(setup.count(kind), count, "{kind}");
    }

    for (args, reason) in [
        (
            ["catalog", "import", "302127"],
            "not a release of a catalog",
        ),
        (["catalog", "import", "deezer:1"], "not found"),
        (["catalog", "import", "bogus:1"], "unknown catalog"),
        (["catalog", "import", "discogs:1"], "DSOT_DISCOGS_TOKEN"),
    ] {
        let error = setup.error(&args);
        assert!(error.contains(reason), "{args:?}: {error}");
    }
    let error = setup.error(&["catalog", "search", "trust", "--provider", "discogs"]);
    assert!(error.contains("DSOT_DISCOGS_TOKEN"), "{error}");
}

#[test]
fn imports_go_on_with_the_next_catalog() {
    let busy = MockHttp::start(|_, _| {
        Response::status(509, &json!("busy")).with_headers("retry-after: 0\r\n")
    });
    let musicbrainz = MockMusicBrainz::start();
    let setup = Setup::new(&[
        ("DSOT_DEEZER_BASE_URL", &busy.url),
        ("DSOT_MUSICBRAINZ_BASE_URL", &musicbrainz.url),
    ]);
    let dir = setup.album();
    let text = setup.text(&["file", "import", &dir, "--to", "music"]);
    let expected = format!("(match 1.00): 2 files to music, from musicbrainz:{RELEASE}");
    assert!(text.contains(&expected), "{text}");
    assert_eq!(busy.requests().len(), 4, "with three retries");
    assert_eq!((setup.count("release"), setup.count("inbox")), (1, 0));

    // Unless only that catalog may be asked.
    let args = [
        "file",
        "import",
        &dir,
        "--to",
        "music",
        "--provider",
        "deezer",
        "--dry-run",
    ];
    let text = setup.text(&args);
    assert!(
        text.contains("not imported") && text.contains("509"),
        "{text}"
    );
}

#[test]
fn unmatched_albums_are_imported_as_a_named_release() {
    let deezer = deezer(&["Some", "Other", "Songs", "Here"]);
    let discogs = discogs();
    let setup = Setup::new(&[
        ("DSOT_CATALOG_PROVIDERS", "deezer,discogs"),
        ("DSOT_DEEZER_BASE_URL", &deezer.url),
        ("DSOT_DISCOGS_BASE_URL", &discogs.url),
        ("DSOT_DISCOGS_TOKEN", TOKEN),
    ]);
    let config = setup.text(&["config", "show"]);
    assert!(
        config.contains("catalog.providers = [deezer, discogs]"),
        "{config}"
    );
    assert!(config.contains("catalog.discogs.token = ***"), "{config}");

    let dir = setup.album();
    let text = setup.text(&["file", "import", &dir, "--to", "music"]);
    let hint = format!("dsot file import '{dir}' --release-id deezer:302127");
    assert!(text.contains(&hint), "{text}");
    let inbox = setup.json(&["inbox", "list"]);
    let content = inbox[0]["content"].as_str().unwrap();
    assert!(content.contains("deezer:302127"), "{content}");

    let args = [
        "file",
        "import",
        &dir,
        "--to",
        "music",
        "--release-id",
        "discogs:249504",
    ];
    let report = setup.json(&args);
    let album = &report["imported"][0];
    assert_eq!(
        (&album["provider"], &album["external_id"]),
        (&json!("discogs"), &json!("249504"))
    );
    assert_eq!(album["files"].as_array().unwrap().len(), 2);
    assert_eq!(setup.count("inbox"), 0, "resolved");
    let releases = setup.json(&["release", "list"]);
    assert_eq!(releases[0]["format"], "Vinyl");

    for extra in ["--as-is", "--mbid=591f767a-b046-3671-afc7-aaea3804dc49"] {
        let error = setup.error(&[&args[..], &[extra]].concat());
        assert!(error.contains("cannot be used"), "{error}");
    }
}
