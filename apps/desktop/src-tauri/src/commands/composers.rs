use dsot_core::app::{ComposerDetails, ComposerInput, ComposerPatch, ComposerSummary};
use dsot_core::model::{Composer, EntityId};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn list_composers(state: Desktop<'_>) -> CommandResult<Vec<ComposerSummary>> {
    Ok(state.app().await?.list_composers().await?)
}

#[tauri::command]
pub async fn get_composer(state: Desktop<'_>, id: EntityId) -> CommandResult<ComposerDetails> {
    Ok(state.app().await?.composer(id).await?)
}

#[tauri::command]
pub async fn create_composer(state: Desktop<'_>, input: ComposerInput) -> CommandResult<Composer> {
    Ok(state.app().await?.create_composer(input).await?)
}

#[tauri::command]
pub async fn update_composer(
    state: Desktop<'_>,
    id: EntityId,
    patch: ComposerPatch,
) -> CommandResult<Composer> {
    Ok(state.app().await?.update_composer(id, patch).await?)
}

#[tauri::command]
pub async fn delete_composer(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    Ok(state.app().await?.delete_composer(id).await?)
}
