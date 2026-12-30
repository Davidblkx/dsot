use dsot_core::app::InboxEntry;
use dsot_core::files::importer;
use dsot_core::model::{self, InboxKind};

use crate::app::{DsotApp, parse_id};
use crate::error::Result;
use crate::records::convert;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum InboxStatus {
    Pending,
    Resolved,
    Failed,
    /// Set by a newer version.
    Unknown,
}

impl From<model::InboxStatus> for InboxStatus {
    fn from(status: model::InboxStatus) -> Self {
        match status {
            model::InboxStatus::Pending => Self::Pending,
            model::InboxStatus::Resolved => Self::Resolved,
            model::InboxStatus::Failed => Self::Failed,
            model::InboxStatus::Custom(_) => Self::Unknown,
        }
    }
}

impl InboxStatus {
    fn filter(self) -> Option<model::InboxStatus> {
        match self {
            Self::Pending => Some(model::InboxStatus::Pending),
            Self::Resolved => Some(model::InboxStatus::Resolved),
            Self::Failed => Some(model::InboxStatus::Failed),
            Self::Unknown => None,
        }
    }
}

/// An album whose files were not imported.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct WaitingAlbum {
    pub title: String,
    pub source_dir: String,
    /// Whether this device has the folder.
    pub is_here: bool,
    /// Like `deezer:302127`, best first.
    pub suggestions: Vec<String>,
}

impl From<importer::WaitingAlbum> for WaitingAlbum {
    fn from(album: importer::WaitingAlbum) -> Self {
        Self {
            title: album.title,
            source_dir: album.source_dir.display().to_string(),
            is_here: album.is_here,
            suggestions: album.suggestions,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct InboxItem {
    pub id: String,
    /// `artist`, `release`, `track`, `link`, `file` or `note`.
    pub kind: String,
    pub content: String,
    pub status: InboxStatus,
    pub resolved_id: Option<String>,
    pub album: Option<WaitingAlbum>,
}

impl From<InboxEntry> for InboxItem {
    fn from(InboxEntry { item, album }: InboxEntry) -> Self {
        Self {
            id: item.id.to_string(),
            kind: item.kind.into(),
            content: item.content,
            status: item.status.into(),
            resolved_id: item.resolved_id.map(|id| id.to_string()),
            album: album.map(Into::into),
        }
    }
}

#[uniffi::export]
impl DsotApp {
    /// All entries without a status.
    #[uniffi::method(default(status = None))]
    pub fn list_inbox(&self, status: Option<InboxStatus>) -> Result<Vec<InboxItem>> {
        let status = status.and_then(InboxStatus::filter);
        self.run(self.app.inbox(status)).map(convert)
    }

    pub fn create_inbox(&self, kind: String, content: String) -> Result<InboxItem> {
        let kind = InboxKind::from_str_lossless(&kind);
        self.run(self.app.create_inbox_item(kind, &content))
            .map(Into::into)
    }

    /// `target_id` is the entry of the library that it became.
    pub fn resolve_inbox(&self, id: String, target_id: String) -> Result<InboxItem> {
        let (id, target) = (parse_id(&id)?, parse_id(&target_id)?);
        self.run(self.app.resolve_inbox_item(id, target))
            .map(Into::into)
    }

    pub fn fail_inbox(&self, id: String) -> Result<InboxItem> {
        let item = self.app.fail_inbox_item(parse_id(&id)?);
        self.run(item).map(Into::into)
    }

    pub fn reopen_inbox(&self, id: String) -> Result<InboxItem> {
        let item = self.app.reopen_inbox_item(parse_id(&id)?);
        self.run(item).map(Into::into)
    }

    pub fn delete_inbox(&self, id: String) -> Result<()> {
        self.run(self.app.delete::<model::InboxItem>(parse_id(&id)?))
    }
}
