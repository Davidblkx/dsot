use dsot_core::app::{AlbumSummary, ReleaseGroupPatch};
use dsot_core::model::{Artist, Composer, EntityId, ReleaseGroup};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn list_albums(state: Desktop<'_>) -> CommandResult<Vec<AlbumSummary>> {
    Ok(state.app().await?.list_albums().await?)
}

#[tauri::command]
pub async fn update_release_group(
    state: Desktop<'_>,
    id: EntityId,
    patch: ReleaseGroupPatch,
) -> CommandResult<ReleaseGroup> {
    Ok(state.app().await?.update_release_group(id, patch).await?)
}

#[tauri::command]
pub async fn set_album_composers(
    state: Desktop<'_>,
    id: EntityId,
    composer_ids: Vec<EntityId>,
) -> CommandResult<Vec<Composer>> {
    let app = state.app().await?;
    Ok(app.set_album_composers(id, composer_ids).await?)
}

#[tauri::command]
pub async fn add_album_contributor(
    state: Desktop<'_>,
    id: EntityId,
    artist_id: EntityId,
) -> CommandResult<Vec<Artist>> {
    let app = state.app().await?;
    Ok(app.add_album_contributor(id, artist_id).await?)
}

#[tauri::command]
pub async fn remove_album_contributor(
    state: Desktop<'_>,
    id: EntityId,
    artist_id: EntityId,
) -> CommandResult<Vec<Artist>> {
    let app = state.app().await?;
    Ok(app.remove_album_contributor(id, artist_id).await?)
}
