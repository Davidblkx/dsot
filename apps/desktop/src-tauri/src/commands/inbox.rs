use dsot_core::app::InboxEntry;
use dsot_core::model::{EntityId, InboxItem, InboxKind, InboxStatus};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn list_inbox(
    state: Desktop<'_>,
    status: Option<InboxStatus>,
) -> CommandResult<Vec<InboxEntry>> {
    Ok(state.app().await?.inbox(status).await?)
}

#[tauri::command]
pub async fn create_inbox_item(
    state: Desktop<'_>,
    kind: InboxKind,
    content: String,
) -> CommandResult<InboxEntry> {
    Ok(state.app().await?.create_inbox_item(kind, &content).await?)
}

#[tauri::command]
pub async fn resolve_inbox_item(
    state: Desktop<'_>,
    id: EntityId,
    target_id: EntityId,
) -> CommandResult<InboxEntry> {
    Ok(state.app().await?.resolve_inbox_item(id, target_id).await?)
}

#[tauri::command]
pub async fn fail_inbox_item(state: Desktop<'_>, id: EntityId) -> CommandResult<InboxEntry> {
    Ok(state.app().await?.fail_inbox_item(id).await?)
}

#[tauri::command]
pub async fn reopen_inbox_item(state: Desktop<'_>, id: EntityId) -> CommandResult<InboxEntry> {
    Ok(state.app().await?.reopen_inbox_item(id).await?)
}

#[tauri::command]
pub async fn delete_inbox_item(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    Ok(state.app().await?.delete::<InboxItem>(id).await?)
}
