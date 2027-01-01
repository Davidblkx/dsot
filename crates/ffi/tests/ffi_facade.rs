//! Uses the library like an app does, from ordinary threads.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of dsot-core")]
#[path = "../../core/tests/common/audio.rs"]
mod audio;
#[allow(dead_code, reason = "shared with the tests of dsot-core")]
#[path = "../../core/tests/common/http.rs"]
mod mock_http;

use std::path::Path;
use std::sync::Arc;

use dsot_ffi::{
    DsotApp, FfiCreateGitHubIssue, FfiError, FfiGitHubIssueKind, FfiIssueContext, ImportRequest,
    InboxStatus, core_version, init_logging,
};
use mock_http::{MockHttp, Response};
use tempfile::TempDir;

struct Phone {
    dir: TempDir,
    app: Arc<DsotApp>,
}

fn open(dir: &Path) -> Result<Arc<DsotApp>, FfiError> {
    let path = |name: &str| dir.join(name).display().to_string();
    DsotApp::open(
        path("data"),
        Some(path("config.toml")),
        Some("Pixel".into()),
    )
}

fn phone() -> Phone {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("music")).unwrap();
    let text = format!(
        "# mine\n[network]\nrelay_enabled = false\n[storage.local.default]\npath = '{}'\n",
        dir.path().join("music").display()
    );
    std::fs::write(dir.path().join("config.toml"), text).unwrap();
    let app = open(dir.path()).unwrap();
    Phone { dir, app }
}

#[test]
fn a_library_is_opened_once_and_again() {
    let phone = phone();
    assert_eq!(phone.app.device_info().unwrap().name, "Pixel");
    let locked = open(phone.dir.path()).err().unwrap();
    assert!(matches!(locked, FfiError::Unavailable { .. }), "{locked}");
    let id = phone
        .app
        .create_artist("Low".into(), None, None)
        .unwrap()
        .id;
    drop(phone.app);
    let app = open(phone.dir.path()).unwrap();
    assert_eq!(app.get_artist(id).unwrap().artist.name, "Low");
}

#[test]
fn artists_are_managed_and_found() {
    let Phone { app, dir: _dir } = phone();
    let artist = app
        .create_artist("Björk".into(), None, Some("Iceland".into()))
        .unwrap();
    app.add_artist_alias(artist.id.clone(), "Bjork G.".into())
        .unwrap();
    let id = || artist.id.clone();
    let updated = app.update_artist(id(), None, Some("Bjork".into()), Some(String::new()));
    let updated = updated.unwrap();
    assert_eq!(updated.sort_name.as_deref(), Some("Bjork"));
    assert_eq!(updated.disambiguation, None);
    assert_eq!(app.get_artist(id()).unwrap().aliases, ["Bjork G."]);
    assert_eq!(app.search("bjo".into()).unwrap().artists, [updated]);
    assert_eq!(app.list_releases(Some(id()), None).unwrap(), []);
    assert_eq!(app.list_release_groups(Some(id())).unwrap(), []);
    assert_eq!(app.list_tracks(None).unwrap(), []);

    app.delete_artist(id()).unwrap();
    assert_eq!(app.list_artists().unwrap(), []);
    let missing = app.get_artist(id()).unwrap_err();
    assert!(matches!(missing, FfiError::NotFound { .. }));
    let invalid = app.get_artist("bogus".into()).unwrap_err();
    assert!(matches!(invalid, FfiError::InvalidInput { .. }));
}

#[test]
fn the_inbox_is_worked_through() {
    let Phone { app, dir: _dir } = phone();
    let note = app
        .create_inbox("note".into(), "Buy tickets".into())
        .unwrap();
    assert_eq!((note.status, &note.album), (InboxStatus::Pending, &None));
    let id = || note.id.clone();
    let artist = app.create_artist("Low".into(), None, None).unwrap().id;
    let resolved = app.resolve_inbox(id(), artist.clone()).unwrap();
    assert_eq!(resolved.resolved_id, Some(artist));
    assert_eq!(app.fail_inbox(id()).unwrap().status, InboxStatus::Failed);
    assert_eq!(app.list_inbox(Some(InboxStatus::Pending)).unwrap(), []);
    assert_eq!(app.reopen_inbox(id()).unwrap().status, InboxStatus::Pending);
    assert_eq!(app.list_inbox(None).unwrap().len(), 1);
    app.delete_inbox(id()).unwrap();
    assert_eq!(app.list_inbox(None).unwrap(), []);
}

#[test]
fn files_are_imported_scanned_and_organized() {
    let phone = phone();
    let app = &phone.app;
    let storages = app.storage_status().unwrap();
    assert_eq!(storages[0].name, "default");
    assert!(storages[0].managed && storages[0].unavailable.is_none());
    let source = phone.dir.path().join("in");
    audio::write_track(&source.join("1.wav"), 1, "1", "Just Like Christmas");
    let request = ImportRequest {
        path: source.display().to_string(),
        volume: None,
        provider: None,
        release_ref: None,
        dry_run: false,
        write_tags: false,
        as_is: true,
        move_files: false,
    };
    let report = app.import_directory(request.clone()).unwrap();
    assert_eq!(report.errors, []);
    assert_eq!(report.imported.len(), 1, "{report:?}");
    let again = app.import_directory(request).unwrap();
    assert_eq!(again.imported[0].already_present, 1);

    let files = app.list_files(Some("default".into()), None).unwrap();
    assert_eq!(files[0].volumes, ["default"]);
    let release = report.imported[0].release_id.clone().unwrap();
    let details = app.get_release(release).unwrap();
    let track = details.tracks[0].clone();
    assert!(track.duration_ms.is_some());
    let recording = app.get_recording(track.recording_id).unwrap();
    assert_eq!(recording.releases, [details.release]);

    let scan = app.storage_scan(Vec::new(), false).unwrap();
    assert_eq!((scan.scanned, scan.unchanged), (1, 1));
    let plan = app.storage_organize("default".into(), true, false).unwrap();
    assert_eq!(plan.planned, []);
    let missing = app.storage_organize("usb".into(), true, false).unwrap_err();
    assert!(matches!(missing, FfiError::NotFound { .. }));
    assert_eq!(app.cache_stats().unwrap().files, 0);
    assert_eq!(app.cache_prune().unwrap().evicted, 0);
}

#[test]
fn dangling_files_are_found_and_deleted() {
    let phone = phone();
    let file = phone.dir.path().join("music/old/a.mp3");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "audio").unwrap();
    let found = phone.app.find_dangling_files(None).unwrap();
    assert_eq!((found.files.len(), found.total_bytes), (1, 5));
    assert_eq!(found.files[0].relative_path, "old/a.mp3");
    let deleted = phone.app.delete_dangling_files(found.files).unwrap();
    assert_eq!((deleted.deleted_count, deleted.freed_bytes), (1, 5));
    assert!(!file.exists() && phone.dir.path().join("music").exists());
    let error = phone.app.find_dangling_files(Some("usb".into()));
    assert!(matches!(error, Err(FfiError::NotFound { .. })));
    assert_eq!(core_version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn storages_are_mirrored_on_request() {
    let phone = phone();
    let refused = phone.app.mirror_now(None).unwrap_err();
    assert!(matches!(refused, FfiError::InvalidInput { .. }));
    let unknown = phone.app.mirror_now(Some("usb".into())).unwrap_err();
    assert!(matches!(unknown, FfiError::NotFound { .. }));

    let patch = r#"{"storage":{"local":{"default":{"auto_mirror":true}}}}"#;
    phone.app.patch_config_json(patch.into()).unwrap();
    let status = phone.app.mirror_status().unwrap();
    assert_eq!(status.enabled_volumes, ["default"]);
    assert_eq!((status.active, status.pending), (false, 0));
    let report = phone.app.mirror_now(None).unwrap();
    assert_eq!(report.volumes, ["default"]);
    assert_eq!((report.completed, report.errors), (0, vec![]));
    assert!(phone.app.mirror_status().unwrap().last_run_ms.is_some());
    let rows = phone.app.storage_status().unwrap();
    assert!(rows[0].auto_mirror && rows[0].mirror_pending == Some(0));
}

#[test]
fn settings_are_changed_as_json() {
    let phone = phone();
    let patch = r#"{"device":{"name":"Fold"},"catalog":{"discogs":{"token":"s3cret"}}}"#;
    let change = phone.app.patch_config_json(patch.into()).unwrap();
    assert!(change.contains(r#""restart_required":true"#), "{change}");
    let shown = phone.app.get_config_json().unwrap();
    assert!(shown.contains("Fold") && !shown.contains("s3cret"));
    let text = std::fs::read_to_string(phone.dir.path().join("config.toml")).unwrap();
    assert!(text.starts_with("# mine\n") && !text.contains("s3cret"));
    for patch in ["{", r#"{"devise":{}}"#, r#"{"http":{"bind":"x"}}"#] {
        let error = phone.app.patch_config_json(patch.into()).unwrap_err();
        assert!(matches!(error, FfiError::InvalidInput { .. }), "{error}");
    }
}

#[test]
fn shared_settings_are_kept_in_the_library() {
    let phone = phone();
    let path = phone.dir.path().join("config.toml");
    let before = std::fs::read_to_string(&path).unwrap();
    let patch = r#"{"playback":{"queue_max_saved":7},"github":{"token":"s3cret"}}"#;
    let change = phone.app.patch_config_json(patch.into()).unwrap();
    let view: serde_json::Value = serde_json::from_str(&change).unwrap();
    assert_eq!(view["restart_required"], false);
    let keys = serde_json::json!(["playback.queue_max_saved", "github.token"]);
    assert_eq!(view["synced_keys"], keys);
    assert_eq!(view["env_overridden_keys"], serde_json::json!([]));
    assert_eq!(view["config"]["playback"]["queue_max_saved"], 7);
    assert_eq!(view["config"]["github"]["token"], "***");
    assert!(!change.contains("s3cret"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn catalogs_are_listed_and_checked() {
    let Phone { app, dir: _dir } = phone();
    let providers = app.catalog_providers();
    let discogs = providers.iter().find(|p| p.name == "discogs").unwrap();
    assert!(!discogs.available && discogs.reason.is_some());
    let query = || "Trust".to_string();
    assert!(
        app.catalog_search(query(), None, Some("x".into()), None)
            .is_err()
    );
    assert!(app.catalog_import("nothing".into()).is_err());
}

#[test]
fn two_devices_pair_and_sync() {
    let (one, two) = (phone(), phone());
    let offline = one.app.create_pairing_ticket().unwrap_err();
    assert!(matches!(offline, FfiError::Unavailable { .. }));
    one.app.create_artist("Low".into(), None, None).unwrap();
    for _ in 0..2 {
        // Going to the background and back.
        one.app.start_network().unwrap();
        one.app.stop_network().unwrap();
    }
    one.app.start_network().unwrap();
    two.app.start_network().unwrap();
    assert!(one.app.device_info().unwrap().online);

    let ticket = one.app.create_pairing_ticket().unwrap();
    two.app.create_artist("Mine".into(), None, None).unwrap();
    let refused = two.app.pair_device(ticket.clone(), false).unwrap_err();
    let FfiError::LibraryNotEmpty { summary, .. } = refused else {
        panic!("{refused:?}");
    };
    assert_eq!((summary.artists, summary.paired_devices), (1, 0));
    let outcome = two.app.pair_device(format!(" {ticket}\n"), true).unwrap();
    assert_eq!(outcome.error, None);
    assert_eq!(two.app.list_artists().unwrap().len(), 1);
    assert_eq!(two.app.list_artists().unwrap()[0].name, "Low");
    let device = two.app.list_devices().unwrap().remove(0);
    let synced = two.app.sync_now(Some(device.endpoint_id.clone())).unwrap();
    assert!(synced[0].stats.is_some(), "{synced:?}");
    two.app.unpair_device(device.endpoint_id).unwrap();
    assert_eq!(two.app.list_devices().unwrap(), []);
    two.app.stop_network().unwrap();
    one.app.stop_network().unwrap();
}

#[test]
fn logs_go_to_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logs/dsot.log");
    assert!(init_logging("loud".into(), None).is_err());
    init_logging("info".into(), Some(path.display().to_string())).unwrap();
    init_logging("info".into(), None).unwrap();
    assert!(path.exists());
}

#[test]
fn issues_are_reported() {
    let github = MockHttp::start(|_, count| match count {
        0 => Response::json(&serde_json::json!({ "number": 7, "html_url": "https://x.org/7" })),
        _ => Response::status(401, &serde_json::json!({ "message": "Bad credentials" })),
    });
    let Phone { app, dir: _dir } = phone();
    let issue = FfiCreateGitHubIssue {
        title: "It broke".into(),
        description: String::new(),
        kind: FfiGitHubIssueKind::Bug,
        context: FfiIssueContext {
            platform: "android".into(),
            screen: "Inbox".into(),
            viewport: None,
            client_info: Some("Pixel".into()),
        },
        attach_logs: true,
    };
    assert!(!app.github_status().unwrap().configured);
    let error = app.create_github_issue(issue.clone()).unwrap_err();
    assert!(matches!(error, FfiError::InvalidInput { .. }), "{error}");

    let patch = serde_json::json!({ "github": { "token": "t0ken", "base_url": github.url } });
    app.patch_config_json(patch.to_string()).unwrap();
    let status = app.github_status().unwrap();
    assert!(status.configured && !status.log_file_available);
    assert_eq!(status.repo, "Davidblkx/dsot");
    let created = app.create_github_issue(issue.clone()).unwrap();
    assert_eq!(
        (created.number, created.html_url.as_str()),
        (7, "https://x.org/7")
    );
    assert!(github.requests()[0].body.contains("| Client | Pixel |"));
    let error = app.create_github_issue(issue).unwrap_err();
    assert!(matches!(error, FfiError::Upstream { .. }), "{error}");
}
