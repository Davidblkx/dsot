//! `/search`, `/artists`, `/release-groups`, `/releases`, `/recordings` and
//! `/tracks`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use dsot_core::app::{
    ArtistDetails, ArtistInput, ArtistPatch, RecordingDetails, RecordingInput, ReleaseDetails,
    ReleaseFilter, ReleaseGroupDetails, ReleaseGroupInput, ReleaseInput, TrackInput,
};
use dsot_core::model::{Artist, ArtistAlias, EntityId, Recording, Release, ReleaseGroup, Track};
use dsot_core::storage::{LibraryEntity, SearchResults};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AppState;
use super::error::{ApiError, ApiResult};
use super::extract::{Body, Id, Params};

type Created<T> = Result<(StatusCode, Json<T>), ApiError>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/search", get(search))
        .route("/artists", get(list::<Artist>).post(create_artist))
        .route(
            "/artists/{id}",
            get(artist).patch(update_artist).delete(remove::<Artist>),
        )
        .route("/artists/{id}/aliases", post(add_alias))
        .route(
            "/release-groups",
            get(release_groups).post(create_release_group),
        )
        .route(
            "/release-groups/{id}",
            get(release_group).delete(remove::<ReleaseGroup>),
        )
        .route("/releases", get(releases).post(create_release))
        .route("/releases/{id}", get(release).delete(remove::<Release>))
        .route("/recordings", get(list::<Recording>).post(create_recording))
        .route(
            "/recordings/{id}",
            get(recording).delete(remove::<Recording>),
        )
        .route("/tracks", get(tracks).post(create_track))
        .route("/tracks/{id}", delete(remove::<Track>))
}

fn created<T>(entity: T) -> Created<T> {
    Ok((StatusCode::CREATED, Json(entity)))
}

#[derive(Deserialize)]
struct SearchParams {
    #[serde(default)]
    q: String,
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct OfArtist {
    artist: Option<EntityId>,
}

#[derive(Deserialize)]
struct OfRelease {
    release: Option<EntityId>,
}

async fn search(
    State(state): State<AppState>,
    Params(params): Params<SearchParams>,
) -> ApiResult<SearchResults> {
    Ok(Json(state.app.search(params.q).await?))
}

async fn list<E: LibraryEntity + Send + 'static>(
    State(state): State<AppState>,
) -> ApiResult<Vec<E>> {
    Ok(Json(state.app.list().await?))
}

async fn remove<E: LibraryEntity>(State(state): State<AppState>, Id(id): Id) -> ApiResult<Value> {
    state.app.delete::<E>(id).await?;
    Ok(Json(json!({ "deleted": id })))
}

async fn artist(State(state): State<AppState>, Id(id): Id) -> ApiResult<ArtistDetails> {
    Ok(Json(state.app.artist(id).await?))
}

async fn create_artist(
    State(state): State<AppState>,
    Body(input): Body<ArtistInput>,
) -> Created<Artist> {
    created(state.app.create_artist(input).await?)
}

async fn update_artist(
    State(state): State<AppState>,
    Id(id): Id,
    Body(patch): Body<ArtistPatch>,
) -> ApiResult<Artist> {
    Ok(Json(state.app.update_artist(id, patch).await?))
}

async fn add_alias(
    State(state): State<AppState>,
    Id(id): Id,
    Body(Name { name }): Body<Name>,
) -> Created<ArtistAlias> {
    created(state.app.add_artist_alias(id, name).await?)
}

async fn release_groups(
    State(state): State<AppState>,
    Params(filter): Params<OfArtist>,
) -> ApiResult<Vec<ReleaseGroup>> {
    Ok(Json(state.app.release_groups(filter.artist).await?))
}

async fn release_group(
    State(state): State<AppState>,
    Id(id): Id,
) -> ApiResult<ReleaseGroupDetails> {
    Ok(Json(state.app.release_group(id).await?))
}

async fn create_release_group(
    State(state): State<AppState>,
    Body(input): Body<ReleaseGroupInput>,
) -> Created<ReleaseGroup> {
    created(state.app.create_release_group(input).await?)
}

async fn releases(
    State(state): State<AppState>,
    Params(filter): Params<ReleaseFilter>,
) -> ApiResult<Vec<Release>> {
    Ok(Json(state.app.releases(filter).await?))
}

async fn release(State(state): State<AppState>, Id(id): Id) -> ApiResult<ReleaseDetails> {
    Ok(Json(state.app.release(id).await?))
}

async fn create_release(
    State(state): State<AppState>,
    Body(input): Body<ReleaseInput>,
) -> Created<Release> {
    created(state.app.create_release(input).await?)
}

async fn recording(State(state): State<AppState>, Id(id): Id) -> ApiResult<RecordingDetails> {
    Ok(Json(state.app.recording(id).await?))
}

async fn create_recording(
    State(state): State<AppState>,
    Body(input): Body<RecordingInput>,
) -> Created<Recording> {
    created(state.app.create_recording(input).await?)
}

async fn tracks(
    State(state): State<AppState>,
    Params(filter): Params<OfRelease>,
) -> ApiResult<Vec<Track>> {
    Ok(Json(state.app.tracks(filter.release).await?))
}

async fn create_track(
    State(state): State<AppState>,
    Body(input): Body<TrackInput>,
) -> Created<Track> {
    created(state.app.create_track(input).await?)
}
