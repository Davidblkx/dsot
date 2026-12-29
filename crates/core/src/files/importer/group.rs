//! Finds the albums in a folder.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::catalog::text::normalize;
use crate::files::scanner::{is_audio, is_hidden};
use crate::files::{AudioProbe, AudioTags, ScanError};
use crate::model::{AudioAsset, Mbid};

/// An audio file outside the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedFile {
    pub path: PathBuf,
    /// Not linked to a recording yet.
    pub asset: AudioAsset,
    /// The disc may come from the name of the folder.
    pub tags: AudioTags,
}

/// Files that seem to be one release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumGroup {
    /// Innermost folder with all of them.
    pub source_dir: PathBuf,
    /// Most common album name, or the name of the folder.
    pub album_hint: String,
    /// Artist of most files; `None` if there is no such.
    pub artist_hint: Option<String>,
    /// Set if all files that name a release name the same one.
    pub release_mbid_hint: Option<Mbid>,
    /// By disc, track number and file name.
    pub tracks: Vec<ProbedFile>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupingReport {
    pub groups: Vec<AlbumGroup>,
    /// Files and folders that could not be read.
    pub errors: Vec<ScanError>,
}

/// Read every audio file below `root` and group them into albums.
pub fn group_directory(root: &Path) -> GroupingReport {
    group_directory_without(root, None)
}

/// Like [`group_directory`], leaving out the folder `skipped`.
pub(super) fn group_directory_without(root: &Path, skipped: Option<&Path>) -> GroupingReport {
    let mut report = GroupingReport::default();
    let mut error = |path: &Path, error: String| {
        report.errors.push(ScanError {
            path: path.display().to_string(),
            error,
        });
    };
    let mut files = Vec::new();
    let walk = WalkDir::new(root).sort_by_file_name().into_iter();
    let is_wanted = |entry: &walkdir::DirEntry| {
        entry.depth() == 0 || !(is_hidden(entry) || Some(entry.path()) == skipped)
    };
    for entry in walk.filter_entry(is_wanted) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(problem) => {
                let path = problem.path().unwrap_or(root).to_path_buf();
                error(&path, problem.to_string());
                continue;
            }
        };
        if !entry.file_type().is_file() || !is_audio(entry.path()) {
            continue;
        }
        match AudioProbe::read(entry.path()) {
            Ok(probe) => files.push(FoundFile::new(root, entry.into_path(), probe)),
            Err(problem) => error(entry.path(), problem.to_string()),
        }
    }
    report.groups = group(files);
    report
}

struct FoundFile {
    file: ProbedFile,
    /// Folder of the album: the parent for folders like `CD 1`.
    folder: PathBuf,
}

impl FoundFile {
    fn new(root: &Path, path: PathBuf, probe: AudioProbe) -> Self {
        let AudioProbe { asset, mut tags } = probe;
        let mut folder = path.parent().unwrap_or(root);
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        if let Some(disc) = disc_of_folder(&name) {
            tags.disc = tags.disc.or(Some(disc));
            if folder != root {
                folder = folder.parent().unwrap_or(root);
            }
        }
        Self {
            folder: folder.to_path_buf(),
            file: ProbedFile { path, asset, tags },
        }
    }

    fn place(&self) -> Option<(u32, u32)> {
        let tags = &self.file.tags;
        tags.track.map(|track| (tags.disc.unwrap_or(1), track))
    }
}

/// `CD1`, `Disc 02`, `disk 3`…
fn disc_of_folder(name: &str) -> Option<u32> {
    let name = name.trim().to_lowercase();
    let mut prefixes = ["cd", "disc", "disk"].into_iter();
    let number = prefixes.find_map(|prefix| name.strip_prefix(prefix))?;
    let number = number.trim_start();
    let is_number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    let number = number.parse().ok().filter(|_| is_number)?;
    (number > 0).then_some(number)
}

/// Whether two files claim to be the same track.
fn collide<'a>(files: impl IntoIterator<Item = &'a FoundFile>) -> bool {
    let mut places = HashSet::new();
    let mut files = files.into_iter().filter_map(FoundFile::place);
    files.any(|place| !places.insert(place))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Album { artist: String, album: String },
    Folder(PathBuf),
}

fn group(files: Vec<FoundFile>) -> Vec<AlbumGroup> {
    let mut by_key: BTreeMap<Key, Vec<FoundFile>> = BTreeMap::new();
    for found in files {
        let tags = &found.file.tags;
        let key = match &tags.album {
            Some(album) => {
                let artist = tags.album_artist.as_ref().or(tags.artist.as_ref());
                Key::Album {
                    artist: artist.map(|name| normalize(name)).unwrap_or_default(),
                    album: normalize(album),
                }
            }
            None => Key::Folder(found.folder.clone()),
        };
        by_key.entry(key).or_default().push(found);
    }
    let mut groups = Vec::new();
    let mut unattributed: BTreeMap<(PathBuf, String), Vec<Vec<FoundFile>>> = BTreeMap::new();
    for (key, files) in by_key {
        for files in split_copies(files) {
            match &key {
                Key::Album { album, .. }
                    if files.iter().all(|f| f.file.tags.album_artist.is_none()) =>
                {
                    let place = (files[0].folder.clone(), album.clone());
                    join_guests(unattributed.entry(place).or_default(), files);
                }
                _ => groups.push(files),
            }
        }
    }
    groups.extend(unattributed.into_values().flatten());
    let mut groups: Vec<_> = groups.into_iter().filter_map(describe).collect();
    groups.sort_by(|a, b| (&a.source_dir, &a.album_hint).cmp(&(&b.source_dir, &b.album_hint)));
    groups
}

/// The same album can be there twice, for example in two formats.
fn split_copies(files: Vec<FoundFile>) -> Vec<Vec<FoundFile>> {
    if !collide(&files) {
        return vec![files];
    }
    let mut by_folder: BTreeMap<PathBuf, Vec<FoundFile>> = BTreeMap::new();
    for found in files {
        let folder = found.folder.clone();
        by_folder.entry(folder).or_default().push(found);
    }
    by_folder.into_values().collect()
}

/// Without an album artist, tracks with a guest or of a compilation look like
/// albums of their own. Files of one folder belong together as long as their
/// track numbers fit.
fn join_guests(groups: &mut Vec<Vec<FoundFile>>, files: Vec<FoundFile>) {
    let is_numbered = |files: &[FoundFile]| files.iter().all(|f| f.place().is_some());
    let fitting = groups.iter_mut().find(|group| {
        is_numbered(group) && is_numbered(&files) && !collide(group.iter().chain(&files))
    });
    match fitting {
        Some(group) => group.extend(files),
        None => groups.push(files),
    }
}

/// `None` without files.
fn describe(files: Vec<FoundFile>) -> Option<AlbumGroup> {
    let mut source_dir = files.first()?.folder.clone();
    while !files.iter().all(|f| f.folder.starts_with(&source_dir)) && source_dir.pop() {}
    let tracks: Vec<_> = files.into_iter().map(|found| found.file).collect();
    Some(from_tracks(source_dir, tracks))
}

pub(super) fn from_tracks(source_dir: PathBuf, mut tracks: Vec<ProbedFile>) -> AlbumGroup {
    tracks.sort_by_cached_key(|file| {
        (
            file.tags.disc.unwrap_or(1),
            file.tags.track.unwrap_or(u32::MAX),
            file.path.clone(),
        )
    });
    let folder = source_dir.file_name().unwrap_or_default().to_string_lossy();
    let album = most_common(tracks.iter().filter_map(|t| t.tags.album.as_deref()));
    let artists = tracks.iter().filter_map(|t| {
        let tags = &t.tags;
        tags.album_artist.as_deref().or(tags.artist.as_deref())
    });
    let named = artists.clone().count();
    let artist = most_common(artists).filter(|(_, count)| count * 2 > named);
    let mut releases = tracks.iter().filter_map(|t| t.tags.release_mbid);
    let release = releases.next();
    AlbumGroup {
        album_hint: album.map_or_else(|| folder.into_owned(), |(name, _)| name.to_string()),
        artist_hint: artist.map(|(name, _)| name.to_string()),
        release_mbid_hint: release.filter(|id| releases.all(|other| other == *id)),
        source_dir,
        tracks,
    }
}

/// The first spelling of the most common name, and how often it appears.
fn most_common<'a>(names: impl Iterator<Item = &'a str>) -> Option<(&'a str, usize)> {
    let mut counts: HashMap<String, (&str, usize, usize)> = HashMap::new();
    for (index, name) in names.enumerate() {
        let entry = counts.entry(normalize(name)).or_insert((name, 0, index));
        entry.1 += 1;
    }
    let best = counts
        .into_values()
        .max_by_key(|(_, count, index)| (*count, std::cmp::Reverse(*index)));
    best.map(|(name, count, _)| (name, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disc_folders_are_recognized() {
        for (name, disc) in [
            ("CD1", Some(1)),
            ("cd 02", Some(2)),
            ("Disc 3", Some(3)),
            ("DISK4", Some(4)),
            ("Disc", None),
            ("CD 0", None),
            ("CD +1", None),
            ("Discovery 1", None),
            ("Disc 1 - Live", None),
        ] {
            assert_eq!(disc_of_folder(name), disc, "{name}");
        }
    }
}
