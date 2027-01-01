mod edit;

use uuid::Uuid;

use super::*;
use crate::config::PlaybackConfig;
use crate::error::DsotError;
use crate::model::Artist;
use crate::model::{AudioAsset, AudioCodec, Playlist, Recording, Release, ReleaseGroup, Track};
use crate::sync::NodeId;

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

/// Recordings of so many minutes, each with a file.
fn songs(store: &mut DsotStore, names: &str, minutes: u64) -> Vec<EntityId> {
    let mut ids = Vec::new();
    for name in names.split_whitespace() {
        let recording = Recording {
            duration_ms: Some(minutes * 60_000),
            ..Recording::new(name)
        };
        let hash = blake3::hash(recording.id.to_string().as_bytes()).to_hex();
        let mut asset = AudioAsset::new(hash.to_string(), AudioCodec::Flac, 1);
        asset.recording_id = Some(recording.id);
        store.library().put(&recording).unwrap();
        store.library().put(&asset).unwrap();
        ids.push(recording.id);
    }
    ids
}

const KEEP_ALL: PlaybackConfig = PlaybackConfig {
    queue_prune_min_duration_secs: 0,
    queue_prune_min_tracks: 0,
    queue_max_saved: 0,
};

fn start_as(
    store: &mut DsotStore,
    device: &str,
    request: StartQueueRequest,
    limits: PlaybackConfig,
) -> Result<QueueDetails> {
    let owner = QueueOwner {
        device_id: device.into(),
        device_name: "PC".into(),
    };
    store.library().start_queue(request, owner, limits)
}

fn start(store: &mut DsotStore, recordings: &[EntityId]) -> QueueDetails {
    let request = StartQueueRequest {
        recordings: recordings.to_vec(),
        ..Default::default()
    };
    start_as(store, "pc", request, KEEP_ALL).unwrap()
}

/// The titles, with the active one in brackets.
fn titles(queue: &QueueDetails) -> String {
    let titles = queue.items.iter().map(|item| {
        if Some(item.id) == queue.queue.active_item_id {
            format!("[{}]", item.title)
        } else {
            item.title.clone()
        }
    });
    titles.collect::<Vec<_>>().join(" ")
}

const ENDED: QueueStep = QueueStep {
    from: None,
    ended: true,
};

/// Titles of the next items, until the queue ends or for five of them.
fn play_through(store: &mut DsotStore, id: EntityId, step: QueueStep) -> String {
    let mut played = Vec::new();
    while played.len() < 5 {
        match store.library().next_queue_item(id, step).unwrap() {
            Some(item) => played.push(item.title),
            None => break,
        }
    }
    played.join(" ")
}

#[test]
fn starting_a_queue_replaces_the_one_of_this_device() {
    let mut store = store();
    let ids = songs(&mut store, "A B C", 4);
    assert!(store.library().active_queue().unwrap().is_none());
    let first = start(&mut store, &ids);
    assert_eq!(titles(&first), "[A] B C");
    assert_eq!(first.queue.name.as_deref(), Some("A"));
    assert!(first.queue.live && first.is_active_here);
    let request = StartQueueRequest {
        recordings: ids.clone(),
        start_recording_id: Some(ids[2]),
        name: Some("Evening".into()),
        ..Default::default()
    };
    let second = start_as(&mut store, "pc", request, KEEP_ALL).unwrap();
    assert_eq!(titles(&second), "A B [C]");
    let mut library = store.library();
    assert!(!library.queue_details(first.queue.id).unwrap().queue.live);
    let listed = library.list_queue_summaries().unwrap();
    assert_eq!(listed[0].queue.name.as_deref(), Some("Evening"));
    assert_eq!(
        (listed[0].track_count, listed[0].total_duration_ms),
        (3, 720_000)
    );
    assert_eq!(listed[0].active_track_title.as_deref(), Some("C"));
    assert!(listed[0].is_active_here && !listed[1].is_active_here);

    let resumed = library.resume_queue(first.queue.id).unwrap();
    assert!(resumed.is_active_here && resumed.queue.live);
    assert!(!library.queue_details(second.queue.id).unwrap().queue.live);
    library.delete_queue(first.queue.id).unwrap();
    assert!(library.active_queue().unwrap().is_none());
    assert!(matches!(
        library.resume_queue(first.queue.id),
        Err(DsotError::NotFound { .. })
    ));
}

#[test]
fn releases_and_albums_are_played_in_order() {
    let mut store = store();
    let ids = songs(&mut store, "A B", 4);
    let artist = Artist::new("Low");
    let mut group = ReleaseGroup::new(artist.id, "Trust");
    let releases = [
        Release::new(group.id, "First"),
        Release::new(group.id, "Second"),
    ];
    let mut library = store.library();
    library.put(&artist).unwrap();
    for (release, order) in releases.iter().zip([[0, 1], [1, 0]]) {
        library.put(release).unwrap();
        for (position, index) in (1..).zip(order) {
            let track = Track::new(release.id, ids[index], position, "x");
            library.put(&track).unwrap();
        }
    }
    library.put(&group).unwrap();
    let album = StartQueueRequest {
        album_id: Some(group.id),
        ..Default::default()
    };
    let queue = start_as(&mut store, "pc", album.clone(), KEEP_ALL).unwrap();
    assert_eq!(
        (titles(&queue).as_str(), queue.queue.name.as_deref()),
        ("[A] B", Some("Trust"))
    );
    assert_eq!(queue.items[0].artist.as_deref(), Some("Low"));
    assert_eq!(queue.items[0].release_title.as_deref(), Some("First"));
    group.default_release_id = Some(releases[1].id);
    store.library().put(&group).unwrap();
    let queue = start_as(&mut store, "pc", album, KEEP_ALL).unwrap();
    assert_eq!(titles(&queue), "[B] A");
    let release = StartQueueRequest {
        release_id: Some(releases[0].id),
        start_index: Some(1),
        ..Default::default()
    };
    let queue = start_as(&mut store, "pc", release.clone(), KEEP_ALL).unwrap();
    assert_eq!(titles(&queue), "A [B]");
    for refused in [
        StartQueueRequest::default(),
        StartQueueRequest {
            album_id: Some(group.id),
            ..release.clone()
        },
        StartQueueRequest {
            start_index: Some(2),
            ..release
        },
    ] {
        let error = start_as(&mut store, "pc", refused, KEEP_ALL).unwrap_err();
        assert!(matches!(error, DsotError::InvalidInput(_)), "{error}");
    }
}

#[test]
fn loops_decide_what_comes_next() {
    let mut store = store();
    let ids = songs(&mut store, "A B C", 4);
    let id = start(&mut store, &ids).queue.id;
    assert_eq!(play_through(&mut store, id, ENDED), "B C");
    let skipped = QueueStep::default();
    let previous = |store: &mut DsotStore| {
        let item = store.library().previous_queue_item(id, skipped).unwrap();
        item.unwrap().title
    };
    assert_eq!([(); 3].map(|()| previous(&mut store)), ["B", "A", "A"]);
    store.library().set_queue_loop(id, LoopMode::Queue).unwrap();
    assert_eq!(previous(&mut store), "C");
    assert_eq!(play_through(&mut store, id, ENDED), "A B C A B");
    store.library().set_queue_loop(id, LoopMode::Track).unwrap();
    assert_eq!(play_through(&mut store, id, ENDED), "B B B B B");
    assert_eq!(play_through(&mut store, id, skipped), "C A B C A");
    let unknown = LoopMode::Custom("twice".into());
    assert!(store.library().set_queue_loop(id, unknown).is_err());
}

#[test]
fn what_cannot_be_played_is_skipped() {
    let mut store = store();
    let ids = songs(&mut store, "A B C", 4);
    let asset = store.library().assets_of(ids[1]).unwrap()[0].id;
    store.library().delete::<AudioAsset>(asset).unwrap();
    let queue = start(&mut store, &ids);
    assert_eq!(titles(&queue), "[A] B C");
    assert_eq!(play_through(&mut store, queue.queue.id, ENDED), "C");
    let queue = start(&mut store, &ids[1..]);
    assert_eq!(titles(&queue), "B [C]");
    let queue = start(&mut store, &ids[1..2]);
    assert_eq!(play_through(&mut store, queue.queue.id, ENDED), "");
    store.library().delete::<Recording>(ids[1]).unwrap();
    assert!(
        store
            .library()
            .queue_details(queue.queue.id)
            .unwrap()
            .items
            .is_empty()
    );
}

#[test]
fn short_and_old_queues_are_deleted() {
    let mut store = store();
    let few = songs(&mut store, "A B", 4);
    let long = songs(&mut store, "C D E F", 12);
    let many = songs(&mut store, "1 2 3 4 5 6 7 8 9 10", 2);
    let defaults = PlaybackConfig::default();
    let begin = |store: &mut DsotStore, device: &str, recordings: &[EntityId], limits| {
        let request = StartQueueRequest {
            recordings: recordings.to_vec(),
            ..Default::default()
        };
        start_as(store, device, request, limits).unwrap().queue.id
    };
    let kept = |store: &mut DsotStore| -> Vec<EntityId> {
        let queues = store.library().list_queue_summaries().unwrap();
        queues
            .into_iter()
            .map(|summary| summary.queue.id)
            .rev()
            .collect()
    };
    let live = begin(&mut store, "nas", &few, KEEP_ALL);
    store.set_active_queue_id(None).unwrap(); // as if it was of another device
    let long = begin(&mut store, "pc", &long, defaults);
    let many = begin(&mut store, "pc", &many, defaults);
    let short = begin(&mut store, "pc", &few, defaults);
    assert_eq!(kept(&mut store), [live, long, many, short]);
    let last = begin(&mut store, "pc", &few, defaults);
    assert_eq!(kept(&mut store), [live, long, many, last]);

    // One that another device shares may still be used there.
    store.library().resume_queue(live).unwrap();
    let limits = PlaybackConfig {
        queue_max_saved: 3,
        ..defaults
    };
    let newest = begin(&mut store, "pc", &few, limits);
    let left = kept(&mut store);
    assert!(left.contains(&live) && left.contains(&newest) && left.len() == 3);
    assert!(!left.contains(&long), "the oldest one");
    let limits = PlaybackConfig {
        queue_prune_min_tracks: 0,
        ..defaults
    };
    begin(&mut store, "pc", &few, limits);
    assert!(kept(&mut store).contains(&newest));
}
