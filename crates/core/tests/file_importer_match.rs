//! Grouping files into albums and finding their releases.

#![cfg(test)]

#[cfg(test)]
mod common;

use std::path::Path;

use common::audio;
use common::catalog::{FakeCatalog, id, release, twins};
use dsot_core::files::importer::{
    AlbumGroup, DEFAULT_MIN_CONFIDENCE, MatchDecision, group_directory, match_album_group,
    score_release,
};
use lofty::tag::ItemKey;
use lofty::tag::ItemKey::{
    AlbumArtist, AlbumTitle, Barcode, MusicBrainzReleaseId, RecordingDate, TrackArtist,
    TrackNumber, TrackTitle,
};
use tempfile::TempDir;

const TRUST: &[&str] = &["Amazing Grace", "Canada", "Candy Girl"];

fn groups(root: &Path) -> Vec<AlbumGroup> {
    let report = group_directory(root);
    assert_eq!(report.errors, []);
    report.groups
}

fn names(group: &AlbumGroup) -> Vec<String> {
    let names = group.tracks.iter().map(|t| t.path.file_name().unwrap());
    names.map(|name| name.to_str().unwrap().into()).collect()
}

fn trust(dir: &Path) {
    for (n, title) in (1..).zip(TRUST) {
        audio::write_track(&dir.join(format!("{title}.wav")), n, &n.to_string(), title);
    }
}

#[test]
fn albums_in_one_folder_are_told_apart() {
    let dir = TempDir::new().unwrap();
    trust(dir.path());
    for (n, title) in [(1_u8, "Two-Step"), (2, "Immune")] {
        let tags = [
            (TrackTitle, title),
            (TrackArtist, "LOW"),
            (AlbumTitle, "Secret Name"),
            (TrackNumber, &n.to_string()),
        ];
        audio::write(
            &dir.path().join(title).with_extension("mp3"),
            &audio::mp3(20 + usize::from(n)),
            &tags,
        );
    }
    std::fs::write(dir.path().join("notes.txt"), "no audio").unwrap();
    std::fs::write(dir.path().join(".hidden.wav"), "no audio").unwrap();
    let groups = groups(dir.path());
    let albums: Vec<_> = groups.iter().map(|g| g.album_hint.as_str()).collect();
    assert_eq!(albums, ["Secret Name", "Trust"]);
    assert_eq!(names(&groups[0]), ["Two-Step.mp3", "Immune.mp3"]);
    assert_eq!(groups[1].artist_hint.as_deref(), Some("Low"));
    assert_eq!(groups[1].source_dir, dir.path());
    assert_eq!(groups[1].tracks.len(), 3);
}

#[test]
fn damaged_files_do_not_hide_others() {
    let dir = TempDir::new().unwrap();
    trust(dir.path());
    std::fs::write(dir.path().join("broken.flac"), "no audio").unwrap();
    let report = group_directory(dir.path());
    assert_eq!((report.groups.len(), report.errors.len()), (1, 1));
    assert!(report.errors[0].path.ends_with("broken.flac"));
    let nothing = group_directory(&dir.path().join("missing"));
    assert_eq!((nothing.groups.len(), nothing.errors.len()), (0, 1));
}

#[test]
fn untagged_files_are_grouped_by_folder_across_discs() {
    let dir = TempDir::new().unwrap();
    for (n, path) in (1..).zip([
        "Low - Trust/Disc 2/02 b.wav",
        "Low - Trust/Disc 2/01 a.wav",
        "Low - Trust/CD1/01 c.wav",
        "Other/x.wav",
    ]) {
        audio::write(&dir.path().join(path), &audio::wav(n), &[]);
    }
    let groups = groups(dir.path());
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].album_hint, "Low - Trust");
    assert_eq!(groups[0].source_dir, dir.path().join("Low - Trust"));
    assert_eq!(groups[0].artist_hint, None);
    assert_eq!(names(&groups[0]), ["01 c.wav", "01 a.wav", "02 b.wav"]);
    let discs: Vec<_> = groups[0].tracks.iter().map(|t| t.tags.disc).collect();
    assert_eq!(discs, [Some(1), Some(2), Some(2)]);
    assert_eq!(groups[1].album_hint, "Other");

    // Importing a single disc does not look outside of it.
    let disc = dir.path().join("Low - Trust/Disc 2");
    let groups = self::groups(&disc);
    assert_eq!((groups.len(), &groups[0].source_dir), (1, &disc));
    assert_eq!(groups[0].tracks[0].tags.disc, Some(2));
}

#[test]
fn guests_and_compilations_stay_on_their_album() {
    let dir = TempDir::new().unwrap();
    let file = |path: &str, seed, artist: &str, number: &str| {
        let tags = [
            (TrackTitle, "Song"),
            (TrackArtist, artist),
            (AlbumTitle, "Greatest Hits"),
            (TrackNumber, number),
        ];
        audio::write(&dir.path().join(path), &audio::wav(seed), &tags);
    };
    file("guest/1.wav", 1, "Low", "1");
    file("guest/2.wav", 2, "Low feat. Someone", "2");
    file("guest/3.wav", 3, "Low", "3");
    file("hits/1.wav", 4, "A", "1");
    file("hits/2.wav", 5, "B", "2");
    // Two albums of the same name.
    file("mixed/1.wav", 6, "Queen", "1");
    file("mixed/2.wav", 7, "ABBA", "1");
    let found: Vec<_> = groups(dir.path())
        .into_iter()
        .map(|g| {
            let folder = g.source_dir.file_name().unwrap().to_str().unwrap();
            (folder.to_string(), g.artist_hint, g.tracks.len())
        })
        .collect();
    let some = |name: &str| Some(name.to_string());
    let expected = [
        ("guest".to_string(), some("Low"), 3),
        ("hits".to_string(), None, 2),
        ("mixed".to_string(), some("ABBA"), 1),
        ("mixed".to_string(), some("Queen"), 1),
    ];
    assert_eq!(found, expected);
}

#[test]
fn copies_of_an_album_are_not_mixed() {
    let dir = TempDir::new().unwrap();
    trust(&dir.path().join("lossless"));
    trust(&dir.path().join("lossy"));
    let groups = groups(dir.path());
    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|g| g.tracks.len() == 3));
}

fn the_group(dir: &TempDir) -> AlbumGroup {
    groups(dir.path()).remove(0)
}

async fn decide(group: &AlbumGroup, catalog: &FakeCatalog) -> MatchDecision {
    match_album_group(group, catalog, DEFAULT_MIN_CONFIDENCE).await
}

#[tokio::test]
async fn the_release_with_the_same_tracks_is_chosen() {
    let dir = TempDir::new().unwrap();
    trust(dir.path());
    let group = the_group(&dir);
    let long: Vec<&str> = TRUST.iter().copied().chain(["Bonus", "Demo"]).collect();
    let catalog = FakeCatalog::with([
        release(1, "Low", "Trust", &[&long]),
        release(2, "Low", "Trust", &[TRUST]),
        release(3, "Low", "Trust", &[&["Other", "Songs", "Entirely"]]),
    ]);
    let MatchDecision::Matched {
        release,
        score,
        track_map,
        ..
    } = decide(&group, &catalog).await
    else {
        panic!("no match")
    };
    assert_eq!((release.external_id, track_map), (id(2), vec![0, 1, 2]));
    assert!(score > 0.99, "{score}");
}

#[tokio::test]
async fn doubtful_matches_are_not_made() {
    let dir = TempDir::new().unwrap();
    trust(dir.path());
    let group = the_group(&dir);
    let only = |release| FakeCatalog::with([release]);

    let catalog = only(release(
        1,
        "Low",
        "Trust",
        &[&["Amazing Grace", "Canada", "Candy Girl", "4", "5"]],
    ));
    let decision = decide(&group, &catalog).await;
    let MatchDecision::Unmatched { candidates } = decision else {
        panic!("{decision:?}")
    };
    assert_eq!(candidates[0].external_id, id(1));
    assert!(candidates[0].score <= 0.70001);

    let catalog = only(release(
        1,
        "Someone",
        "Trust",
        &[&["Not", "These", "Songs"]],
    ));
    let decision = decide(&group, &catalog).await;
    assert!(matches!(decision, MatchDecision::Unmatched { .. }));

    let decision = decide(&group, &twins("Low", "Trust", TRUST)).await;
    assert!(matches!(decision, MatchDecision::Ambiguous { candidates } if candidates.len() == 2));

    let decision = decide(&group, &FakeCatalog::default()).await;
    assert_eq!(decision, MatchDecision::Unmatched { candidates: vec![] });

    let mut catalog = only(release(1, "Low", "Trust", &[TRUST]));
    catalog.broken = Some(509);
    let decision = decide(&group, &catalog).await;
    assert!(matches!(decision, MatchDecision::ProviderError(e) if e.contains("509")));
}

#[tokio::test]
async fn an_embedded_release_id_settles_it() {
    let dir = TempDir::new().unwrap();
    let write = |release: &str, name: &str, n: u16| {
        let tags = [
            (TrackTitle, name),
            (AlbumArtist, "Low"),
            (AlbumTitle, "Misspelled"),
            (TrackNumber, &n.to_string()),
            (MusicBrainzReleaseId, release),
        ];
        audio::write(
            &dir.path().join(name).with_extension("wav"),
            &audio::wav(n),
            &tags,
        );
    };
    for (n, title) in (1..).zip(TRUST) {
        write(&id(2), title, n);
    }
    let catalog = FakeCatalog::with([
        release(1, "Low", "Trust", &[TRUST]),
        release(2, "Low", "Trust", &[TRUST]),
    ]);
    let decision = decide(&the_group(&dir), &catalog).await;
    assert!(
        matches!(decision, MatchDecision::Matched { ref release, score: 1.0, .. } if release.external_id == id(2))
    );
    assert_eq!(catalog.requests(), 1);

    // An id that is wrong about the tracks is only one more candidate.
    let catalog = FakeCatalog::with([
        release(2, "Low", "Trust", &[&["Only one"]]),
        release(3, "Low", "Misspelled", &[TRUST]),
    ]);
    let decision = decide(&the_group(&dir), &catalog).await;
    assert!(
        matches!(decision, MatchDecision::Matched { release, .. } if release.external_id == id(3))
    );

    write(&id(1), TRUST[2], 3);
    assert_eq!(the_group(&dir).release_mbid_hint, None);
}

#[test]
fn durations_and_order_count_without_titles() {
    let dir = TempDir::new().unwrap();
    for n in 1..=2 {
        audio::write(
            &dir.path().join(format!("Trust/{n}.wav")),
            &audio::wav(n),
            &[],
        );
    }
    let group = the_group(&dir);
    let mut fitting = release(1, "Low", "Trust", &[&["A", "B"]]);
    for track in &mut fitting.tracks {
        track.recording.duration_ms = Some(2_000);
    }
    let score = score_release(&group, &fitting);
    assert!((score - 0.925).abs() < 0.001, "{score}");
    for track in &mut fitting.tracks {
        track.recording.duration_ms = Some(9_100);
    }
    let score = score_release(&group, &fitting);
    assert!((score - 0.775).abs() < 0.001, "{score}");
}

#[test]
fn files_are_matched_by_title_when_numbers_do_not_help() {
    let dir = TempDir::new().unwrap();
    // Both discs numbered from 1, without disc numbers.
    let discs: [&[&str]; 2] = [&["One", "Two"], &["Three", "Four"]];
    for (seed, (n, title)) in (1..).zip([(1, "One"), (2, "Two"), (1, "Three"), (2, "Four")]) {
        audio::write_track(
            &dir.path().join(title).with_extension("wav"),
            seed,
            &n.to_string(),
            title,
        );
    }
    let group = the_group(&dir);
    let score = score_release(&group, &release(1, "Low", "Trust", &discs));
    assert!(score > 0.99, "{score}");
}

#[tokio::test]
async fn one_of_several_pressings_is_chosen() {
    let pressing = |digit, date: Option<&str>, barcode: &str| {
        let mut pressing = release(digit, "Low", "Trust", &[TRUST]);
        pressing.release_date = date.map(Into::into);
        pressing.barcode = Some(barcode.into());
        pressing
    };
    let mut catalog = FakeCatalog::with([
        pressing(1, None, "111"),
        pressing(2, Some("2010-05-01"), "222"),
        pressing(3, Some("2002-09-24"), "333"),
        pressing(4, Some("2002-10-01"), "444"),
    ]);
    // Small differences in spelling do not make another album.
    catalog.releases[2].tracks[0].title = "Amazing Grace!".into();
    let chosen = async |catalog: &FakeCatalog, tags: &[(ItemKey, &str)]| {
        let dir = TempDir::new().unwrap();
        trust(dir.path());
        let first = [
            (TrackTitle, TRUST[0]),
            (TrackArtist, "Low"),
            (AlbumTitle, "Trust"),
            (TrackNumber, "1"),
        ];
        let path = dir.path().join("Amazing Grace.wav");
        audio::write(&path, &audio::wav(1), &[&first, tags].concat());
        match decide(&the_group(&dir), catalog).await {
            MatchDecision::Matched { release, .. } => Some(release.external_id),
            _ => None,
        }
    };
    assert_eq!(chosen(&catalog, &[]).await, Some(id(3)), "the earliest");
    let date = [(RecordingDate, "2010")];
    assert_eq!(chosen(&catalog, &date).await, Some(id(2)));
    let barcode = [(RecordingDate, "2010"), (Barcode, "444")];
    assert_eq!(chosen(&catalog, &barcode).await, Some(id(4)));

    // Another album that fits as well still needs a decision.
    for (release, group) in catalog.releases.iter_mut().zip([6, 7]) {
        release.release_group.mbid = Some(id(group).parse().unwrap());
    }
    assert_eq!(chosen(&catalog, &[]).await, None);
}
