use dsot_core::app::{
    FileDetails, FileFilter, FileSummary, ImportRequest, MirrorReport, MirrorStatus,
    OrganizeOutcome, OrganizeRequest, ScanRequest,
};
use dsot_core::files::importer::ImportReport;
use dsot_core::files::{
    CacheStatus, DanglingFileRef, DanglingFilesReport, DeleteDanglingReport, PruneReport,
    ScanReport, StorageStatus,
};
use dsot_core::model::EntityId;

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn storage_status(state: Desktop<'_>) -> CommandResult<Vec<StorageStatus>> {
    Ok(state.app().await?.storage_status().await?)
}

#[tauri::command]
pub async fn storage_scan(state: Desktop<'_>, request: ScanRequest) -> CommandResult<ScanReport> {
    Ok(state.app().await?.scan(request).await?)
}

#[tauri::command]
pub async fn storage_organize(
    state: Desktop<'_>,
    request: OrganizeRequest,
) -> CommandResult<OrganizeOutcome> {
    Ok(state.app().await?.organize(request).await?)
}

#[tauri::command]
pub async fn mirror_status(state: Desktop<'_>) -> CommandResult<MirrorStatus> {
    Ok(state.app().await?.mirror_status().await?)
}

#[tauri::command]
pub async fn mirror_now(state: Desktop<'_>, volume: Option<String>) -> CommandResult<MirrorReport> {
    Ok(state.app().await?.mirror_now(volume).await?)
}

#[tauri::command]
pub async fn find_dangling_files(
    state: Desktop<'_>,
    volume: Option<String>,
) -> CommandResult<DanglingFilesReport> {
    Ok(state.app().await?.find_dangling_files(volume).await?)
}

#[tauri::command]
pub async fn delete_dangling_files(
    state: Desktop<'_>,
    files: Vec<DanglingFileRef>,
) -> CommandResult<DeleteDanglingReport> {
    Ok(state.app().await?.delete_dangling_files(files).await?)
}

#[tauri::command]
pub async fn import_directory(
    state: Desktop<'_>,
    request: ImportRequest,
) -> CommandResult<ImportReport> {
    Ok(state.app().await?.import_directory(request).await?)
}

#[tauri::command]
pub async fn list_files(state: Desktop<'_>, filter: FileFilter) -> CommandResult<Vec<FileSummary>> {
    Ok(state.app().await?.files(filter).await?)
}

#[tauri::command]
pub async fn get_file(state: Desktop<'_>, id: EntityId) -> CommandResult<FileDetails> {
    Ok(state.app().await?.file(id).await?)
}

#[tauri::command]
pub async fn pin_file(state: Desktop<'_>, id: EntityId, fetch: bool) -> CommandResult<FileDetails> {
    Ok(state.app().await?.pin_file(id, fetch).await?)
}

#[tauri::command]
pub async fn unpin_file(state: Desktop<'_>, id: EntityId) -> CommandResult<FileDetails> {
    Ok(state.app().await?.unpin_file(id).await?)
}

#[tauri::command]
pub async fn cache_stats(state: Desktop<'_>) -> CommandResult<CacheStatus> {
    Ok(state.app().await?.cache_status().await?)
}

#[tauri::command]
pub async fn cache_prune(state: Desktop<'_>, max_bytes: Option<u64>) -> CommandResult<PruneReport> {
    Ok(state.app().await?.cache_prune(max_bytes).await?)
}
