//! Responses of the Discogs API.

use serde::Deserialize;

use crate::catalog::discogs_pos::whole_track;

#[derive(Deserialize)]
pub(super) struct SearchPage {
    pub results: Vec<Found>,
}

#[derive(Deserialize)]
pub(super) struct Found {
    pub id: u64,
    pub title: String,
    pub year: Option<String>,
    pub country: Option<String>,
    /// Starts with the medium; the rest describes it, such as `Album`.
    #[serde(default)]
    pub format: Vec<String>,
    #[serde(default)]
    pub label: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Artist {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub namevariations: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Release {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<Credit>,
    pub master_id: Option<u64>,
    pub year: Option<u32>,
    pub released: Option<String>,
    pub country: Option<String>,
    #[serde(default)]
    pub labels: Vec<Named>,
    #[serde(default)]
    pub formats: Vec<Named>,
    #[serde(default)]
    pub identifiers: Vec<Identifier>,
    #[serde(default)]
    pub tracklist: Vec<Row>,
}

#[derive(Deserialize)]
pub(super) struct Credit {
    pub id: Option<u64>,
    pub name: String,
}

#[derive(Deserialize)]
pub(super) struct Named {
    pub name: String,
}

#[derive(Deserialize)]
pub(super) struct Identifier {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub value: String,
}

/// A line of the track list, which can be a track, a heading, or an index: a
/// title for the lines in `sub_tracks`.
#[derive(Deserialize)]
pub(super) struct Row {
    #[serde(default)]
    pub position: String,
    #[serde(default, rename = "type_")]
    kind: String,
    pub title: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub artists: Vec<Credit>,
    #[serde(default)]
    sub_tracks: Vec<Row>,
}

/// The tracks of a list, without headings.
pub(super) fn listed_tracks(rows: Vec<Row>) -> Vec<Row> {
    let mut tracks = Vec::with_capacity(rows.len());
    for mut row in rows {
        match row.kind.as_str() {
            "track" | "" => tracks.push(row),
            "index" => {
                let parts = std::mem::take(&mut row.sub_tracks);
                if let Some(position) = medley(&parts) {
                    tracks.push(Row { position, ..row });
                } else {
                    tracks.extend(listed_tracks(parts));
                }
            }
            _ => {}
        }
    }
    tracks
}

/// The position of the one track that all parts are in, if so.
fn medley(parts: &[Row]) -> Option<String> {
    let track = whole_track(&parts.first()?.position)?;
    let is_same = |part: &Row| whole_track(&part.position) == Some(track);
    parts.iter().all(is_same).then(|| track.to_string())
}
