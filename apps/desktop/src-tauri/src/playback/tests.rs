use dsot_core::app::{QueueDetails, ScanRequest, StartQueueRequest};
use dsot_core::config::ConfigLoadOptions;
use dsot_core::model::{LoopMode, Queue, Recording};
use lofty::tag::ItemKey;
use tempfile::TempDir;

use super::*;

#[allow(dead_code, reason = "shared with the tests of the core")]
#[path = "../../../../../crates/core/tests/common/audio.rs"]
mod audio;

/// A queue with files that are only headers, so that no sound is made.
async fn setup(titles: &[&str]) -> (TempDir, App, QueueDetails) {
    let dir = tempfile::tempdir().unwrap();
    let music = dir.path().join("music");
    std::fs::create_dir(&music).unwrap();
    let text = format!(
        "[network]\nenabled = false\n[storage.local.default]\npath = '{}'\n",
        music.display()
    );
    std::fs::write(dir.path().join("config.toml"), text).unwrap();
    let app = App::open(ConfigLoadOptions {
        config_path: Some(dir.path().join("config.toml")),
        data_dir: Some(dir.path().join("data")),
        ..Default::default()
    });
    let app = app.unwrap();
    for (title, number) in titles.iter().zip(1..) {
        let file = music.join(format!("{title}.flac"));
        let tags = [
            (ItemKey::TrackTitle, *title),
            (ItemKey::TrackArtist, "Low"),
            (ItemKey::AlbumTitle, "Trust"),
        ];
        audio::write(&file, &audio::flac(number), &tags);
    }
    app.scan(ScanRequest::default()).await.unwrap();
    let mut recordings = app.list::<Recording>().await.unwrap();
    recordings.sort_by(|a, b| a.title.cmp(&b.title));
    assert_eq!(recordings.len(), titles.len());
    let request = StartQueueRequest {
        recordings: recordings.iter().map(|recording| recording.id).collect(),
        ..Default::default()
    };
    let queue = app.start_queue(request).await.unwrap();
    (dir, app, queue)
}

fn title(snapshot: &DesktopSnapshot) -> Option<&str> {
    let track = snapshot.playback.track.as_ref();
    track.map(|track| track.title.as_str())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_user_skips_through_a_queue() {
    let (_dir, app, queue) = setup(&["A", "B"]).await;
    let player = Arc::new(DesktopPlayback::default());
    let now = player.skip(&app, true).await.unwrap();
    assert_eq!(title(&now), Some("B"), "after the one that was active");
    assert_eq!(now.position.unwrap().item_id, queue.items[1].id);
    let json = serde_json::to_value(&now).unwrap();
    assert_eq!(json["queue_item_id"], queue.items[1].id.to_string());
    assert_eq!(json["status"], "error", "only a header");
    let now = player.skip(&app, false).await.unwrap();
    assert_eq!(title(&now), Some("A"));
    let active = app.active_queue().await.unwrap().unwrap();
    assert_eq!(active.queue.active_item_id, Some(queue.items[0].id));

    app.remove_queue_item(queue.queue.id, queue.items[0].id)
        .await
        .unwrap();
    let now = player.skip(&app, true).await.unwrap();
    assert_eq!(title(&now), Some("B"), "not skipped");
    let now = player.skip(&app, true).await.unwrap();
    assert!(
        now.position.is_none() && now.playback.error.is_none(),
        "the end"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queue_goes_on_by_itself() {
    let (_dir, app, queue) = setup(&["A", "B", "C"]).await;
    let player = Arc::new(DesktopPlayback::default());
    let position = |index: usize| QueuePosition {
        queue_id: queue.queue.id,
        item_id: queue.items[index].id,
    };
    let recording = Wanted::Recording(queue.items[0].recording_id);
    let wish = player
        .start(&app, recording, Some(position(0)))
        .await
        .unwrap();
    // None of them can be played, so it gets to the end at once.
    player.follow(&app, wish, position(0)).await;
    assert_eq!(player.snapshot().position, Some(position(2)));
    assert_eq!(title(&player.snapshot()), Some("C"));
    assert!(!player.snapshot().continues);

    // It does not try forever.
    app.set_queue_loop(queue.queue.id, LoopMode::Queue)
        .await
        .unwrap();
    let wish = player
        .start(&app, recording, Some(position(0)))
        .await
        .unwrap();
    player.follow(&app, wish, position(0)).await;
    assert_eq!(
        player.snapshot().position,
        Some(position(1)),
        "the fifth one"
    );

    // What the user does in the meantime counts.
    player.stop().await.unwrap();
    player.follow(&app, wish, position(0)).await;
    assert_eq!(player.snapshot().position, None);
    app.delete::<Queue>(queue.queue.id).await.unwrap();
    let wish = player
        .start(&app, recording, Some(position(0)))
        .await
        .unwrap();
    player.follow(&app, wish, position(0)).await;
    assert_eq!(player.snapshot().position, Some(position(0)));
}
