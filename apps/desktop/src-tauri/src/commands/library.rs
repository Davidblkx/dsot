use dsot_core::app::{
    ArtistDetails, ArtistInput, ArtistPatch, ArtistSummary, RecordingDetails, RecordingInput,
    ReleaseDetails, ReleaseFilter, ReleaseGroupDetails, ReleaseGroupInput, ReleaseInput,
    TrackInput,
};
use dsot_core::model::{Artist, ArtistAlias, EntityId, Recording, Release, ReleaseGroup, Track};
use dsot_core::storage::SearchResults;

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn search(state: Desktop<'_>, q: String) -> CommandResult<SearchResults> {
    Ok(state.app().await?.search(q).await?)
}

#[tauri::command]
pub async fn list_artists(state: Desktop<'_>) -> CommandResult<Vec<ArtistSummary>> {
    Ok(state.app().await?.list_artist_summaries().await?)
}

#[tauri::command]
pub async fn get_artist(state: Desktop<'_>, id: EntityId) -> CommandResult<ArtistDetails> {
    Ok(state.app().await?.artist(id).await?)
}

#[tauri::command]
pub async fn create_artist(state: Desktop<'_>, input: ArtistInput) -> CommandResult<Artist> {
    Ok(state.app().await?.create_artist(input).await?)
}

#[tauri::command]
pub async fn update_artist(
    state: Desktop<'_>,
    id: EntityId,
    patch: ArtistPatch,
) -> CommandResult<Artist> {
    Ok(state.app().await?.update_artist(id, patch).await?)
}

#[tauri::command]
pub async fn add_artist_alias(
    state: Desktop<'_>,
    id: EntityId,
    name: String,
) -> CommandResult<ArtistAlias> {
    Ok(state.app().await?.add_artist_alias(id, name).await?)
}

#[tauri::command]
pub async fn delete_artist(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    Ok(state.app().await?.delete::<Artist>(id).await?)
}

#[tauri::command]
pub async fn list_release_groups(
    state: Desktop<'_>,
    artist: Option<EntityId>,
) -> CommandResult<Vec<ReleaseGroup>> {
    Ok(state.app().await?.release_groups(artist).await?)
}

#[tauri::command]
pub async fn get_release_group(
    state: Desktop<'_>,
    id: EntityId,
) -> CommandResult<ReleaseGroupDetails> {
    Ok(state.app().await?.release_group(id).await?)
}

#[tauri::command]
pub async fn create_release_group(
    state: Desktop<'_>,
    input: ReleaseGroupInput,
) -> CommandResult<ReleaseGroup> {
    Ok(state.app().await?.create_release_group(input).await?)
}

#[tauri::command]
pub async fn delete_release_group(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    Ok(state.app().await?.delete::<ReleaseGroup>(id).await?)
}

#[tauri::command]
pub async fn list_releases(
    state: Desktop<'_>,
    filter: ReleaseFilter,
) -> CommandResult<Vec<Release>> {
    Ok(state.app().await?.releases(filter).await?)
}

#[tauri::command]
pub async fn get_release(state: Desktop<'_>, id: EntityId) -> CommandResult<ReleaseDetails> {
    Ok(state.app().await?.release(id).await?)
}

#[tauri::command]
pub async fn create_release(state: Desktop<'_>, input: ReleaseInput) -> CommandResult<Release> {
    Ok(state.app().await?.create_release(input).await?)
}

#[tauri::command]
pub async fn delete_release(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    Ok(state.app().await?.delete::<Release>(id).await?)
}

#[tauri::command]
pub async fn list_recordings(state: Desktop<'_>) -> CommandResult<Vec<Recording>> {
    Ok(state.app().await?.list().await?)
}

#[tauri::command]
pub async fn get_recording(state: Desktop<'_>, id: EntityId) -> CommandResult<RecordingDetails> {
    Ok(state.app().await?.recording(id).await?)
}

#[tauri::command]
pub async fn create_recording(
    state: Desktop<'_>,
    input: RecordingInput,
) -> CommandResult<Recording> {
    Ok(state.app().await?.create_recording(input).await?)
}

#[tauri::command]
pub async fn delete_recording(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    Ok(state.app().await?.delete::<Recording>(id).await?)
}

#[tauri::command]
pub async fn list_tracks(
    state: Desktop<'_>,
    release: Option<EntityId>,
) -> CommandResult<Vec<Track>> {
    Ok(state.app().await?.tracks(release).await?)
}

#[tauri::command]
pub async fn create_track(state: Desktop<'_>, input: TrackInput) -> CommandResult<Track> {
    Ok(state.app().await?.create_track(input).await?)
}

#[tauri::command]
pub async fn delete_track(state: Desktop<'_>, id: EntityId) -> CommandResult<()> {
    Ok(state.app().await?.delete::<Track>(id).await?)
}
