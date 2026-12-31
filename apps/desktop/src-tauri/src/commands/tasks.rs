use dsot_core::app::TaskInfo;

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn list_tasks(state: Desktop<'_>) -> CommandResult<Vec<TaskInfo>> {
    Ok(state.app().await?.tasks())
}

#[tauri::command]
pub async fn cancel_task(state: Desktop<'_>, id: u64) -> CommandResult<bool> {
    Ok(state.app().await?.cancel_task(id))
}

#[tauri::command]
pub async fn clear_finished_tasks(state: Desktop<'_>) -> CommandResult<usize> {
    Ok(state.app().await?.clear_finished_tasks())
}
