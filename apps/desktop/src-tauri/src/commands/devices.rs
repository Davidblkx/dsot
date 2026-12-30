use dsot_core::app::{DeviceList, PairReport, SyncOutcome};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn list_devices(state: Desktop<'_>) -> CommandResult<DeviceList> {
    Ok(state.app().await?.device_list().await?)
}

#[tauri::command]
pub async fn create_invite(state: Desktop<'_>) -> CommandResult<String> {
    Ok(state.app().await?.invite().await?)
}

#[tauri::command]
pub async fn pair_device(state: Desktop<'_>, ticket: String) -> CommandResult<PairReport> {
    Ok(state.app().await?.pair(&ticket).await?)
}

#[tauri::command]
pub async fn unpair_device(state: Desktop<'_>, id: String) -> CommandResult<()> {
    state.app().await?.unpair(id).await?;
    Ok(())
}

#[tauri::command]
pub async fn sync_now(
    state: Desktop<'_>,
    target: Option<String>,
) -> CommandResult<Vec<SyncOutcome>> {
    Ok(state.app().await?.sync(target).await?)
}
