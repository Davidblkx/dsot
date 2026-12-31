//! Which files are looked at, and how they are called.

use std::path::Path;

use walkdir::DirEntry;

const EXTENSIONS: &[&str] = &["flac", "mp3", "opus", "ogg", "m4a", "aac", "wav"];

pub(in crate::files) fn is_hidden(entry: &DirEntry) -> bool {
    entry.file_name().to_string_lossy().starts_with('.')
}

pub(in crate::files) fn is_audio(path: &Path) -> bool {
    let extension = path.extension().and_then(|ext| ext.to_str());
    extension.is_some_and(|ext| {
        EXTENSIONS
            .iter()
            .any(|known| ext.eq_ignore_ascii_case(known))
    })
}

/// Path below `root` with `/` separators on every platform.
pub(in crate::files) fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let segments: Option<Vec<_>> = path
        .strip_prefix(root)
        .ok()?
        .iter()
        .map(|segment| segment.to_str())
        .collect();
    Some(segments?.join("/"))
}
