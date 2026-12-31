use dsot_core::app::{
    CatalogArtistSearchReport, CatalogArtistSearchRequest, DuplicateArtistGroup,
    EnrichArtistReport, EnrichArtistRequest, MergeArtistsReport, MergeArtistsRequest,
};
use dsot_core::catalog::CatalogArtistDetails;
use dsot_core::model::EntityId;

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn duplicate_artist_groups(
    state: Desktop<'_>,
) -> CommandResult<Vec<DuplicateArtistGroup>> {
    Ok(state.app().await?.duplicate_artist_groups().await?)
}

#[tauri::command]
pub async fn merge_artists(
    state: Desktop<'_>,
    request: MergeArtistsRequest,
) -> CommandResult<MergeArtistsReport> {
    Ok(state.app().await?.merge_artists(request).await?)
}

#[tauri::command]
pub async fn enrich_artist(
    state: Desktop<'_>,
    id: EntityId,
    request: EnrichArtistRequest,
) -> CommandResult<EnrichArtistReport> {
    Ok(state.app().await?.enrich_artist(id, request).await?)
}

#[tauri::command]
pub async fn search_catalog_artists(
    state: Desktop<'_>,
    query: CatalogArtistSearchRequest,
) -> CommandResult<CatalogArtistSearchReport> {
    Ok(state.app().await?.search_catalog_artists(query).await?)
}

#[tauri::command]
pub async fn lookup_catalog_artist(
    state: Desktop<'_>,
    provider: String,
    external_id: String,
) -> CommandResult<CatalogArtistDetails> {
    let app = state.app().await?;
    Ok(app.lookup_catalog_artist(&provider, &external_id).await?)
}
