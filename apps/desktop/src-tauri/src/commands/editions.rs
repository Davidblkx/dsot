use dsot_core::app::{
    CreateVirtualEditionRequest, EditionCandidatesReport, ReleaseDetails, VirtualEditionPreview,
};
use dsot_core::model::EntityId;

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn edition_candidates(
    state: Desktop<'_>,
    id: EntityId,
) -> CommandResult<EditionCandidatesReport> {
    Ok(state.app().await?.edition_candidates(id).await?)
}

#[tauri::command]
pub async fn preview_virtual_edition(
    state: Desktop<'_>,
    id: EntityId,
    provider: String,
    external_id: String,
) -> CommandResult<VirtualEditionPreview> {
    let app = state.app().await?;
    let preview = app.preview_virtual_edition(id, &provider, &external_id);
    Ok(preview.await?)
}

#[tauri::command]
pub async fn create_virtual_edition(
    state: Desktop<'_>,
    id: EntityId,
    request: CreateVirtualEditionRequest,
) -> CommandResult<ReleaseDetails> {
    Ok(state
        .app()
        .await?
        .create_virtual_edition(id, request)
        .await?)
}
