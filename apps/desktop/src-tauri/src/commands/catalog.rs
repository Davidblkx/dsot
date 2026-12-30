use dsot_core::app::{CatalogSearchReport, CatalogSearchRequest};
use dsot_core::catalog::{ImportedRelease, ProviderStatus};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn catalog_providers(state: Desktop<'_>) -> CommandResult<Vec<ProviderStatus>> {
    Ok(state.app().await?.catalog_providers())
}

#[tauri::command]
pub async fn catalog_search(
    state: Desktop<'_>,
    query: CatalogSearchRequest,
) -> CommandResult<CatalogSearchReport> {
    Ok(state.app().await?.catalog_search(query).await?)
}

#[tauri::command]
pub async fn catalog_import(
    state: Desktop<'_>,
    release_ref: String,
) -> CommandResult<ImportedRelease> {
    Ok(state.app().await?.catalog_import(&release_ref).await?)
}
