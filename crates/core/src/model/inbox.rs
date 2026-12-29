use serde::{Deserialize, Serialize};

use super::EntityId;

lossless_enum! {
    /// What an inbox item refers to.
    InboxKind {
        Artist = "artist",
        Release = "release",
        Track = "track",
        Link = "link",
        File = "file",
        Note = "note",
    }
}

lossless_enum! {
    /// Processing state of an inbox item.
    #[derive(Default)]
    InboxStatus {
        #[default]
        Pending = "pending",
        Resolved = "resolved",
        Failed = "failed",
    }
}

/// Something captured quickly, to be matched to the catalog later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxItem {
    pub id: EntityId,
    pub kind: InboxKind,
    pub content: String,
    pub status: InboxStatus,
    pub resolved_id: Option<EntityId>,
    #[serde(default)]
    pub deleted: bool,
}

impl InboxItem {
    pub fn new(kind: InboxKind, content: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            kind,
            content: content.into(),
            status: InboxStatus::Pending,
            resolved_id: None,
            deleted: false,
        }
    }

    /// Mark as resolved to a library entity.
    pub fn resolve(&mut self, target_id: EntityId) {
        self.status = InboxStatus::Resolved;
        self.resolved_id = Some(target_id);
    }

    pub fn mark_failed(&mut self) {
        self.status = InboxStatus::Failed;
        self.resolved_id = None;
    }

    pub fn reopen(&mut self) {
        self.status = InboxStatus::Pending;
        self.resolved_id = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_keep_status_and_target_consistent() {
        let target = EntityId::new();
        let mut item = InboxItem::new(InboxKind::Link, "https://example.com");
        assert_eq!(
            (&item.status, item.resolved_id),
            (&InboxStatus::Pending, None)
        );

        item.resolve(target);
        assert_eq!(
            (&item.status, item.resolved_id),
            (&InboxStatus::Resolved, Some(target))
        );

        item.mark_failed();
        assert_eq!(
            (&item.status, item.resolved_id),
            (&InboxStatus::Failed, None)
        );

        item.resolve(target);
        item.reopen();
        assert_eq!(
            (&item.status, item.resolved_id),
            (&InboxStatus::Pending, None)
        );
    }
}
