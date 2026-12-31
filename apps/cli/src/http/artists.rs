//! Lists, merges and completes artists: `/artists` and `/catalog/artists`.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use dsot_core::app::{
    ArtistSummary, CatalogArtistSearchReport, CatalogArtistSearchRequest, DuplicateArtistGroup,
    EnrichArtistReport, EnrichArtistRequest, MergeArtistsReport, MergeArtistsRequest,
};
use dsot_core::catalog::CatalogArtistDetails;

use super::AppState;
use super::error::ApiResult;
use super::extract::{Body, Id, Params};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/artists", get(list))
        .route("/artists/duplicates", get(duplicates))
        .route("/artists/merge", post(merge))
        .route("/artists/{id}/enrich", post(enrich))
        .route("/catalog/artists/search", get(search))
        .route("/catalog/artists/{provider}/{external_id}", get(lookup))
}

async fn list(State(state): State<AppState>) -> ApiResult<Vec<ArtistSummary>> {
    Ok(Json(state.app.list_artist_summaries().await?))
}

async fn duplicates(State(state): State<AppState>) -> ApiResult<Vec<DuplicateArtistGroup>> {
    Ok(Json(state.app.duplicate_artist_groups().await?))
}

async fn merge(
    State(state): State<AppState>,
    Body(request): Body<MergeArtistsRequest>,
) -> ApiResult<MergeArtistsReport> {
    Ok(Json(state.app.merge_artists(request).await?))
}

async fn enrich(
    State(state): State<AppState>,
    Id(id): Id,
    Body(request): Body<EnrichArtistRequest>,
) -> ApiResult<EnrichArtistReport> {
    Ok(Json(state.app.enrich_artist(id, request).await?))
}

async fn search(
    State(state): State<AppState>,
    Params(request): Params<CatalogArtistSearchRequest>,
) -> ApiResult<CatalogArtistSearchReport> {
    Ok(Json(state.app.search_catalog_artists(request).await?))
}

async fn lookup(
    State(state): State<AppState>,
    Path((provider, external_id)): Path<(String, String)>,
) -> ApiResult<CatalogArtistDetails> {
    let artist = state.app.lookup_catalog_artist(&provider, &external_id);
    Ok(Json(artist.await?))
}
