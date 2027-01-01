//! Playlists and queues like an app uses them.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of dsot-core")]
#[path = "../../core/tests/common/audio.rs"]
mod audio;

use std::sync::Arc;

use dsot_ffi::{DsotApp, ListItem, LoopMode, StartQueueRequest};
use tempfile::TempDir;

fn open() -> (TempDir, Arc<DsotApp>) {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).display().to_string();
    let text = format!(
        "[network]\nenabled = false\n[storage.local.default]\npath = '{}'\n",
        path("music")
    );
    std::fs::write(path("config.toml"), text).unwrap();
    let app = DsotApp::open(
        path("data"),
        Some(path("config.toml")),
        Some("phone".into()),
    );
    let app = app.unwrap();
    for (title, seed) in [("A", 1), ("B", 2)] {
        let file = dir.path().join("music").join(format!("{title}.wav"));
        audio::write_track(&file, seed, &seed.to_string(), title);
    }
    app.storage_scan(vec![], false).unwrap();
    (dir, app)
}

fn titles(items: &[ListItem]) -> Vec<&str> {
    items.iter().map(|item| item.title.as_str()).collect()
}

#[test]
fn a_playlist_is_played_and_saved() {
    let (_dir, app) = open();
    let [a, b] = ["a", "b"].map(|title| {
        let found = app.search(title.into()).unwrap().recordings;
        found[0].id.clone()
    });
    let created = app.create_playlist("Mix".into(), None, vec![a]).unwrap();
    let playlist = created.playlist.id;
    let added = app
        .add_to_playlist(playlist.clone(), vec![b.clone()])
        .unwrap();
    assert_eq!(titles(&added.items), ["A", "B"]);
    assert!(added.items[0].playable);
    assert_eq!(added.items[0].artist.as_deref(), Some("Low"));
    let last = added.items[1].id.clone();
    let moved = app
        .reorder_playlist_item(playlist.clone(), last.clone(), 0)
        .unwrap();
    assert_eq!(titles(&moved.items), ["B", "A"]);
    let described = app
        .update_playlist(playlist.clone(), None, Some("x".into()))
        .unwrap();
    assert_eq!(
        (described.name.as_str(), described.description.as_deref()),
        ("Mix", Some("x"))
    );
    assert_eq!(app.search("mix".into()).unwrap().playlists, [described]);
    let copy = app.duplicate_playlist(playlist.clone(), None).unwrap();
    app.remove_playlist_item(playlist.clone(), last).unwrap();
    assert_eq!(app.list_playlists().unwrap()[0].track_count, 1);

    assert!(app.active_queue().unwrap().is_none());
    let queue = app.start_queue(StartQueueRequest {
        playlist_id: Some(copy.playlist.id),
        start_index: Some(1),
        ..Default::default()
    });
    let queue = queue.unwrap();
    let id = queue.queue.id.clone();
    assert!(queue.queue.live && queue.queue.is_active_here);
    assert_eq!(queue.active_item_id.as_ref(), Some(&queue.items[1].id));
    assert_eq!(
        app.list_queues().unwrap()[0].active_track_title.as_deref(),
        Some("A")
    );
    let more = app.enqueue(vec![b], true).unwrap();
    assert_eq!(titles(&more.items), ["B", "A", "B"]);
    let looped = app.set_queue_loop(id.clone(), LoopMode::Queue).unwrap();
    assert_eq!(looped.queue.loop_mode, LoopMode::Queue);
    let next = app
        .next_queue_item(id.clone(), None, true)
        .unwrap()
        .unwrap();
    assert_eq!(next.id, more.items[2].id);
    let first = app
        .next_queue_item(id.clone(), Some(next.id), true)
        .unwrap();
    assert_eq!(first.unwrap().id, more.items[0].id);
    let last = app.previous_queue_item(id.clone(), None).unwrap();
    assert_eq!(last.unwrap().id, more.items[2].id);
    app.shuffle_queue(id.clone()).unwrap();
    let synced = app.sync_queue_to_playlist(id.clone(), playlist).unwrap();
    assert_eq!(titles(&synced.items), ["B", "A"]);
    let saved = app
        .save_queue_as_playlist(id.clone(), "Saved".into())
        .unwrap();
    assert_eq!(titles(&saved.items), ["B", "A"]);
    app.delete_queue(id.clone()).unwrap();
    assert!(app.resume_queue(id).is_err());
}
