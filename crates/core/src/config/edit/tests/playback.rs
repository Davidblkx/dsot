use super::*;

#[test]
fn the_limits_for_queues_are_edited() {
    let setup = Setup::new(TEXT);
    let patch = json!({ "playback": {
        "queue_prune_min_duration_secs": 0, "queue_max_saved": 7,
    } });
    let playback = setup.apply(patch).unwrap().config.playback;
    assert_eq!(playback.queue_prune_min_duration_secs, 0);
    assert_eq!(playback.queue_prune_min_tracks, 4, "the default");
    assert_eq!(playback.queue_max_saved, 7);
    assert!(setup.text().contains("queue_max_saved = 7"));
}
