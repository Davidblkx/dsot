//! Inbox entries of albums that need a decision.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{AlbumGroup, InboxRoutedAlbum, ScoredCandidate};
use crate::error::Result;
use crate::files::LocalStorage;
use crate::model::{EntityId, InboxItem, InboxKind, InboxStatus};

const SUGGESTIONS: &str = "; suggested releases: ";

/// What the entry of an album says about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaitingAlbum {
    pub title: String,
    pub source_dir: PathBuf,
    /// Whether this device has the folder. Entries are synced, files are not.
    pub is_here: bool,
    /// Like `deezer:302127`, best first.
    pub suggestions: Vec<String>,
}

impl WaitingAlbum {
    /// `None` if an entry is about something else.
    pub fn of(item: &InboxItem) -> Option<Self> {
        if item.kind != InboxKind::Release || !item.content.contains(" files not imported: ") {
            return None;
        }
        let (before, album) = item.content.split_once("; album \"")?;
        let (title, source_dir) = album.split_once("\" in ")?;
        let suggestions = before.split_once(SUGGESTIONS).map(|(_, ids)| ids);
        Some(Self {
            title: title.to_string(),
            is_here: Path::new(source_dir).is_dir(),
            source_dir: source_dir.into(),
            suggestions: suggestions.map_or_else(Vec::new, |ids| {
                ids.split(", ").map(str::to_string).collect()
            }),
        })
    }
}

/// End of the entry of an album, by which it is found again.
pub(super) fn reference(group: &AlbumGroup) -> String {
    format!(
        "album \"{}\" in {}",
        group.album_hint,
        group.source_dir.display()
    )
}

fn content(group: &AlbumGroup, routed: &InboxRoutedAlbum) -> String {
    let mut text = format!(
        "{} files not imported: {}",
        routed.track_count, routed.reason
    );
    let ids: Vec<_> = routed
        .suggestions
        .iter()
        .map(ScoredCandidate::reference)
        .collect();
    if !ids.is_empty() {
        text = format!("{text}{SUGGESTIONS}{}", ids.join(", "));
    }
    format!("{text}; {}", reference(group))
}

fn is_about(item: &InboxItem, reference: &str) -> bool {
    item.kind == InboxKind::Release
        && item.status == InboxStatus::Pending
        && item.content.ends_with(&format!("; {reference}"))
}

/// Add an entry for an album, or update the one that is waiting already.
pub(super) fn queue(
    storage: &LocalStorage,
    group: &AlbumGroup,
    routed: &InboxRoutedAlbum,
) -> Result<()> {
    let (reference, content) = (reference(group), content(group, routed));
    storage.store().with(|store| {
        let mut library = store.library();
        let mut waiting = library.inbox(Some(&InboxStatus::Pending))?.into_iter();
        let item = match waiting.find(|item| is_about(item, &reference)) {
            Some(item) => InboxItem { content, ..item },
            None => InboxItem::new(InboxKind::Release, content),
        };
        library.put(&item)
    })
}

/// Close the entries of albums that are imported now.
pub(super) fn resolve(
    storage: &LocalStorage,
    references: &[String],
    entity: Option<EntityId>,
) -> Result<()> {
    let Some(entity) = entity else {
        return Ok(());
    };
    storage.store().with(|store| {
        let mut library = store.library();
        for mut item in library.inbox(Some(&InboxStatus::Pending))? {
            if references
                .iter()
                .any(|reference| is_about(&item, reference))
            {
                item.resolve(entity);
                library.put(&item)?;
            }
        }
        Ok(())
    })
}
