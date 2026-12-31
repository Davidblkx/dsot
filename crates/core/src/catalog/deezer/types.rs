//! Responses of the Deezer API.

use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Page<T> {
    pub data: Vec<T>,
    pub next: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Artist {
    pub id: u64,
    pub name: String,
}

#[derive(Deserialize)]
pub(super) struct Album {
    pub id: u64,
    pub title: String,
    pub upc: Option<String>,
    pub label: Option<String>,
    pub release_date: Option<String>,
    pub record_type: Option<String>,
    pub nb_tracks: Option<usize>,
    pub artist: Artist,
    pub tracks: Option<Page<Track>>,
}

#[derive(Deserialize)]
pub(super) struct Track {
    pub id: u64,
    pub title: String,
    /// In seconds.
    pub duration: Option<u64>,
    pub isrc: Option<String>,
    pub disk_number: Option<u32>,
    pub track_position: Option<u32>,
    pub artist: Option<Artist>,
}
