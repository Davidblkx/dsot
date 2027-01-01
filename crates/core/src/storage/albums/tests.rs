use uuid::Uuid;

use super::*;
use crate::model::{AudioAsset, AudioCodec, Recording, ReleaseGroupComposer, Track};
use crate::storage::{CreateVirtualEditionRequest, DsotStore, VirtualTrackInput};
use crate::sync::NodeId;

fn store() -> DsotStore {
    DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap()
}

fn album(
    library: &mut LibraryService<'_>,
    artist: &Artist,
    title: &str,
    kind: ReleaseGroupType,
) -> ReleaseGroup {
    let group = ReleaseGroup {
        primary_type: kind,
        ..ReleaseGroup::new(artist.id, title)
    };
    library.put(&group).unwrap();
    group
}

fn release(library: &mut LibraryService<'_>, album: &ReleaseGroup, date: Option<&str>) -> Release {
    let release = Release {
        release_date: date.map(str::to_string),
        ..Release::new(album.id, &album.title)
    };
    library.put(&release).unwrap();
    release
}

fn titles(albums: &[AlbumSummary]) -> Vec<&str> {
    let titles = albums.iter().map(|album| &*album.release_group.title);
    titles.collect()
}

#[test]
fn an_album_opens_its_default_or_only_release() {
    let mut store = store();
    let mut library = store.library();
    let miles = Artist::new("Miles Davis");
    library.put(&miles).unwrap();
    let mut group = album(
        &mut library,
        &miles,
        "Kind of Blue",
        ReleaseGroupType::Album,
    );
    let summary = |library: &LibraryService<'_>| library.list_albums().unwrap().remove(0);
    let empty = summary(&library);
    assert_eq!((empty.release_count, empty.effective_release_id), (0, None));
    assert_eq!(empty.effective_year, None);

    let remaster = release(&mut library, &group, Some("2009-01-20"));
    let only = summary(&library);
    assert_eq!(only.effective_release_id, Some(remaster.id));
    assert_eq!(only.effective_year, Some(2009));
    assert_eq!(only.artist_name, "Miles Davis");

    let original = release(&mut library, &group, Some("1959"));
    release(&mut library, &group, Some("unknown"));
    let several = summary(&library);
    assert_eq!(several.release_count, 3);
    assert_eq!(several.effective_release_id, None);
    assert_eq!(several.effective_year, Some(1959));

    group.default_release_id = Some(original.id);
    group.first_release_year = Some(1958);
    library.put(&group).unwrap();
    let chosen = summary(&library);
    assert_eq!(chosen.effective_release_id, Some(original.id));
    assert_eq!(chosen.effective_year, Some(1958));

    library.delete::<Release>(original.id).unwrap();
    assert_eq!(summary(&library).effective_release_id, None);
    // The default can also be a release that was moved to another album.
    let other = album(&mut library, &miles, "Other", ReleaseGroupType::Album);
    let moved = release(&mut library, &other, None);
    group.default_release_id = Some(moved.id);
    library.put(&group).unwrap();
    assert_eq!(summary(&library).effective_release_id, None);
    let dates = library.editions_of(group.id).unwrap().into_iter();
    let dates: Vec<_> = dates.filter_map(|release| release.release_date).collect();
    assert_eq!(dates, ["2009-01-20", "unknown"]);
}

#[test]
fn a_discography_has_sections_by_year() {
    use ReleaseGroupType as Type;
    let mut store = store();
    let mut library = store.library();
    let (nirvana, other) = (Artist::new("Nirvana"), Artist::new("Other"));
    library.put(&nirvana).unwrap();
    library.put(&other).unwrap();
    for (title, kind, year) in [
        ("In Utero", Type::Album, Some(1993)),
        ("Bleach", Type::Album, Some(1989)),
        ("Undated", Type::Unknown, None),
        ("MTV Unplugged", Type::Live, Some(1994)),
        ("Sliver", Type::Single, Some(1990)),
        ("Blew", Type::Ep, Some(1989)),
        ("Hits", Type::Compilation, Some(2002)),
        ("Score", Type::Soundtrack, Some(1996)),
        ("Tape", Type::Custom("mixtape".into()), Some(1988)),
    ] {
        let mut group = album(&mut library, &nirvana, title, kind);
        group.first_release_year = year;
        library.put(&group).unwrap();
    }
    // One by a recording, one by hand, and one that is both.
    let song = Recording {
        artist_id: Some(nirvana.id),
        ..Recording::new("Song")
    };
    library.put(&song).unwrap();
    for (title, year, plays, contributes) in [
        ("Both", "2003", true, true),
        ("Mix", "2001", true, false),
        ("Split", "1991", false, true),
        ("Neither", "1990", false, false),
    ] {
        let group = album(&mut library, &other, title, Type::Album);
        let release = release(&mut library, &group, Some(year));
        if plays {
            let track = Track::new(release.id, song.id, 1, "Song");
            library.put(&track).unwrap();
        }
        if contributes {
            library.add_album_contributor(group.id, nirvana.id).unwrap();
        }
    }

    let found = library.artist_discography(nirvana.id).unwrap();
    assert_eq!(titles(&found.albums), ["Bleach", "In Utero", "Undated"]);
    assert_eq!(titles(&found.live_albums), ["MTV Unplugged"]);
    assert_eq!(titles(&found.eps_and_singles), ["Blew", "Sliver"]);
    assert_eq!(
        titles(&found.compilations_and_soundtracks),
        ["Tape", "Score", "Hits"]
    );
    assert_eq!(titles(&found.appears_on), ["Split", "Mix", "Both"]);
    let others = library.artist_discography(other.id).unwrap();
    assert_eq!((others.albums.len(), others.appears_on.len()), (4, 0));
}

#[test]
fn contributors_are_added_once_and_removed_completely() {
    let mut store = store();
    let mut library = store.library();
    let (main, guest) = (Artist::new("Main"), Artist::new("Guest"));
    library.put(&main).unwrap();
    library.put(&guest).unwrap();
    let group = album(&mut library, &main, "Album", ReleaseGroupType::Album);
    let error = library.add_album_contributor(group.id, main.id);
    assert!(matches!(error, Err(DsotError::InvalidInput(_))));
    library.add_album_contributor(group.id, guest.id).unwrap();
    library.add_album_contributor(group.id, guest.id).unwrap();
    let links = library.list::<ReleaseGroupContributor>().unwrap();
    assert_eq!(links.len(), 1);
    // Another device had the same idea.
    let twin = ReleaseGroupContributor::new(group.id, guest.id);
    library.put(&twin).unwrap();
    let contributors = library.contributors_of(group.id).unwrap();
    assert_eq!(contributors, std::slice::from_ref(&guest));
    library
        .remove_album_contributor(group.id, guest.id)
        .unwrap();
    assert!(library.contributors_of(group.id).unwrap().is_empty());
    let error = library.remove_album_contributor(group.id, guest.id);
    assert!(matches!(error, Err(DsotError::NotFound { .. })));
}

#[test]
fn composers_are_linked_to_albums() {
    let mut store = store();
    let mut library = store.library();
    let pianist = Artist::new("Maurizio Pollini");
    library.put(&pianist).unwrap();
    let [chopin, debussy] = ["Frédéric Chopin", "Claude Debussy"].map(Composer::new);
    library.put(&chopin).unwrap();
    library.put(&debussy).unwrap();
    let group = album(&mut library, &pianist, "Études", ReleaseGroupType::Album);
    let both = [chopin.id, debussy.id, chopin.id];
    let set = library.set_album_composers(group.id, &both).unwrap();
    assert_eq!(set, [debussy.clone(), chopin.clone()]);
    // Linked a second time by another device.
    let twin = ReleaseGroupComposer::new(group.id, chopin.id);
    library.put(&twin).unwrap();
    let counts = library.list_composer_summaries().unwrap();
    assert_eq!(counts[1].album_count, 1);
    assert_eq!(library.list_albums().unwrap()[0].composers, set);

    library.set_album_composers(group.id, &[chopin.id]).unwrap();
    let links = library.list::<ReleaseGroupComposer>().unwrap();
    assert_eq!(links.len(), 1);
    let by_chopin = library.albums_by_composer(chopin.id).unwrap();
    assert_eq!(by_chopin[0].artist_name, "Maurizio Pollini");
    assert!(library.albums_by_composer(debussy.id).unwrap().is_empty());
    let unknown = library.set_album_composers(group.id, &[EntityId::new()]);
    assert!(matches!(unknown, Err(DsotError::NotFound { .. })));
    assert_eq!(library.composers_of(group.id).unwrap().len(), 1);

    let found = library.search("frederic").unwrap().composers;
    assert_eq!(found, std::slice::from_ref(&chopin));
    library.delete_composer(chopin.id).unwrap();
    assert!(library.list::<ReleaseGroupComposer>().unwrap().is_empty());
    assert!(library.search("frederic").unwrap().composers.is_empty());
    assert!(library.list_albums().unwrap()[0].composers.is_empty());
}

#[test]
fn files_belong_to_the_original_of_a_virtual_edition() {
    let mut store = store();
    let mut library = store.library();
    let low = Artist::new("Low");
    library.put(&low).unwrap();
    let group = album(&mut library, &low, "Trust", ReleaseGroupType::Album);
    let source = release(&mut library, &group, None);
    let recording = Recording::new("Canada");
    library.put(&recording).unwrap();
    let asset = AudioAsset::new("ab".repeat(32), AudioCodec::Flac, 1);
    library.put(&asset).unwrap();
    let track = VirtualTrackInput {
        disc_number: 1,
        position: 1,
        title: "Canada".into(),
        recording_id: Some(recording.id),
        duration_ms: None,
    };
    let request = CreateVirtualEditionRequest {
        title: "Trust".into(),
        tracks: vec![track],
        ..Default::default()
    };
    let created = library.create_virtual_edition(source.id, &request).unwrap();
    // Newer than the virtual one, but still the place of the files.
    let track = Track::new(source.id, recording.id, 9, "Canada");
    library.put(&track).unwrap();
    let placements = library.placements_of(recording.id).unwrap().into_iter();
    let places: Vec<_> = placements.map(|placement| placement.release.id).collect();
    assert_eq!(places, [source.id, created.id]);
    let again = library.create_virtual_edition(created.id, &request);
    assert!(matches!(again, Err(DsotError::InvalidInput(_))));
}
