use super::*;
use crate::storage::PlaylistDetails;

fn playlist_titles(playlist: &PlaylistDetails) -> String {
    let titles: Vec<_> = playlist.items.iter().map(|i| i.title.as_str()).collect();
    titles.join(" ")
}

fn playlist(store: &mut DsotStore, name: &str, recordings: &[EntityId]) -> PlaylistDetails {
    let playlist = Playlist::new(name, 1);
    store
        .library()
        .create_playlist(&playlist, recordings)
        .unwrap()
}

#[test]
fn items_are_added_moved_and_removed() {
    let mut store = store();
    let ids = songs(&mut store, "A B C D", 4);
    let queue = start(&mut store, &ids[..2]);
    let id = queue.queue.id;
    let (a, b) = (queue.items[0].id, queue.items[1].id);
    let mut library = store.library();
    library.add_to_queue(id, &ids[2..3], false).unwrap();
    let queue = library.add_to_queue(id, &[ids[3], ids[0]], true).unwrap();
    assert_eq!(titles(&queue), "[A] D A B C");
    assert_eq!(
        titles(&library.reorder_queue_item(id, b, 0).unwrap()),
        "B [A] D A C"
    );
    assert_eq!(
        titles(&library.reorder_queue_item(id, b, 99).unwrap()),
        "[A] D A C B"
    );
    assert_eq!(
        titles(&library.remove_queue_item(id, a).unwrap()),
        "[D] A C B"
    );
    library.set_active_queue_item(id, b).unwrap();
    let queue = library.remove_queue_item(id, b).unwrap();
    assert_eq!(titles(&queue), "D A [C]");
    for item in queue.items {
        library.remove_queue_item(id, item.id).unwrap();
    }
    assert_eq!(
        library.queue_details(id).unwrap().queue.active_item_id,
        None
    );
    assert_eq!(library.next_queue_item(id, ENDED).unwrap(), None);
    assert_eq!(
        titles(&library.add_to_queue(id, &ids[1..2], true).unwrap()),
        "[B]"
    );
    assert!(library.remove_queue_item(id, a).is_err());
}

#[test]
fn there_is_always_room_to_move_items() {
    let mut store = store();
    let ids = songs(&mut store, "A B C", 4);
    let mut queue = start(&mut store, &ids);
    let id = queue.queue.id;
    for _ in 0..100 {
        let last = queue.items[2].id;
        queue = store.library().reorder_queue_item(id, last, 1).unwrap();
        assert_eq!(queue.items[1].id, last);
    }
    assert_eq!(titles(&queue), "[A] B C");
}

#[test]
fn a_removed_item_plays_to_its_end_and_then_the_next_one_follows() {
    let mut store = store();
    let ids = songs(&mut store, "A B C", 4);
    let queue = start(&mut store, &ids);
    let (id, a) = (queue.queue.id, queue.items[0].id);
    let mut library = store.library();
    assert_eq!(titles(&library.remove_queue_item(id, a).unwrap()), "[B] C");
    let from = QueueStep {
        from: Some(a),
        ended: true,
    };
    assert_eq!(
        library.next_queue_item(id, from).unwrap().unwrap().title,
        "B"
    );
    // Asking twice for what comes after the same item changes nothing.
    assert_eq!(
        library.next_queue_item(id, from).unwrap().unwrap().title,
        "B"
    );
    // Another device removed the active item without choosing a new one.
    let b = library
        .queue_details(id)
        .unwrap()
        .queue
        .active_item_id
        .unwrap();
    library.delete::<QueueItem>(b).unwrap();
    assert_eq!(titles(&library.queue_details(id).unwrap()), "[C]");
}

#[test]
fn shuffling_keeps_what_was_played() {
    let mut store = store();
    let names: Vec<_> = (10..50).map(|n| n.to_string()).collect();
    let ids = songs(&mut store, &names.join(" "), 4);
    let queue = start(&mut store, &ids);
    let id = queue.queue.id;
    let active = queue.items[9].id;
    store.library().set_active_queue_item(id, active).unwrap();
    let shuffled = store.library().shuffle_queue(id).unwrap();
    assert_eq!(shuffled.queue.active_item_id, Some(active));
    assert_eq!(shuffled.items[..10], queue.items[..10]);
    let order = |queue: &QueueDetails| queue.items.iter().map(|i| i.id).collect::<Vec<_>>();
    let (mut before, mut after) = (order(&queue), order(&shuffled));
    assert_ne!(before, after);
    before.sort();
    after.sort();
    assert_eq!(before, after);
}

#[test]
fn a_queue_only_follows_its_playlist_when_asked() {
    let mut store = store();
    let ids = songs(&mut store, "A B C D", 4);
    let list = playlist(&mut store, "Mix", &ids[..3]);
    let request = StartQueueRequest {
        playlist_id: Some(list.playlist.id),
        start_index: Some(1),
        ..Default::default()
    };
    let queue = start_as(&mut store, "pc", request, KEEP_ALL).unwrap();
    assert_eq!(queue.queue.source_playlist_id, Some(list.playlist.id));
    let id = queue.queue.id;
    let mut library = store.library();
    library
        .add_to_playlist(list.playlist.id, &ids[3..])
        .unwrap();
    library
        .remove_playlist_item(list.playlist.id, list.items[0].id)
        .unwrap();
    library
        .reorder_playlist_item(list.playlist.id, list.items[1].id, 2)
        .unwrap();
    assert_eq!(titles(&library.queue_details(id).unwrap()), "A [B] C");
    let synced = library
        .sync_queue_to_playlist(id, list.playlist.id)
        .unwrap();
    assert_eq!(titles(&synced), "C D [B]");
    assert_eq!(synced.items[2].id, queue.items[1].id);
    assert_eq!(synced.items[0].id, queue.items[2].id, "used again");

    let other = Playlist::new("Other", 1);
    library.create_playlist(&other, &[ids[0], ids[0]]).unwrap();
    let synced = library.sync_queue_to_playlist(id, other.id).unwrap();
    assert_eq!(titles(&synced), "[B] A A");
    let saved = library.save_queue_as_playlist(id, "Saved").unwrap();
    assert_eq!(playlist_titles(&saved), "B A A");
    let empty = Playlist::new("Empty", 1);
    library.create_playlist(&empty, &[]).unwrap();
    assert!(library.sync_queue_to_playlist(id, empty.id).is_err());
}
