//! Things to sort out later.

use serde::Serialize;

use super::{App, required};
use crate::error::Result;
use crate::files::importer::WaitingAlbum;
use crate::model::{EntityId, InboxItem, InboxKind, InboxStatus};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InboxEntry {
    #[serde(flatten)]
    pub item: InboxItem,
    /// Set if this is about an album that was not imported.
    pub album: Option<WaitingAlbum>,
}

impl From<InboxItem> for InboxEntry {
    fn from(item: InboxItem) -> Self {
        let album = WaitingAlbum::of(&item);
        Self { item, album }
    }
}

impl App {
    pub async fn inbox(&self, status: Option<InboxStatus>) -> Result<Vec<InboxEntry>> {
        let items = self
            .library(move |library| library.inbox(status.as_ref()))
            .await?;
        Ok(items.into_iter().map(InboxEntry::from).collect())
    }

    pub async fn create_inbox_item(&self, kind: InboxKind, content: &str) -> Result<InboxEntry> {
        let item = InboxItem::new(kind, required("the content", content)?);
        self.change_inbox_item(move |_| Ok(item)).await
    }

    pub async fn resolve_inbox_item(&self, id: EntityId, target: EntityId) -> Result<InboxEntry> {
        self.update_inbox_item(id, move |item| item.resolve(target))
            .await
    }

    pub async fn fail_inbox_item(&self, id: EntityId) -> Result<InboxEntry> {
        self.update_inbox_item(id, InboxItem::mark_failed).await
    }

    pub async fn reopen_inbox_item(&self, id: EntityId) -> Result<InboxEntry> {
        self.update_inbox_item(id, InboxItem::reopen).await
    }

    async fn update_inbox_item(
        &self,
        id: EntityId,
        change: impl FnOnce(&mut InboxItem) + Send + 'static,
    ) -> Result<InboxEntry> {
        self.change_inbox_item(move |library| {
            let mut item: InboxItem = library.require(id)?;
            change(&mut item);
            Ok(item)
        })
        .await
    }

    async fn change_inbox_item(
        &self,
        build: impl FnOnce(&crate::storage::LibraryService<'_>) -> Result<InboxItem> + Send + 'static,
    ) -> Result<InboxEntry> {
        let item = self.library(move |library| {
            let item = build(library)?;
            library.put(&item)?;
            Ok(item)
        });
        item.await.map(InboxEntry::from)
    }
}
