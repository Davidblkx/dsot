//! Imports as a release that the user named.

use std::path::Path;

use super::entries::Source;
use super::group::from_tracks;
use super::score::complete_map;
use super::{AlbumGroup, inbox, score_release};
use crate::catalog::CatalogProvider;
use crate::error::{DsotError, Result};

/// Lowest score at which files that look like several albums are accepted as
/// the one release that the user named.
const MIN_JOINED_SCORE: f32 = 0.6;

/// Fit all files to a release the user chose, whatever they looked like.
pub(super) async fn named_release(
    source_dir: &Path,
    mut groups: Vec<AlbumGroup>,
    provider: &dyn CatalogProvider,
    id: &str,
) -> Result<(AlbumGroup, Vec<String>, Source)> {
    if groups.is_empty() {
        let message = format!("no audio files in {}", source_dir.display());
        return Err(DsotError::Import(message));
    }
    let release = provider.lookup_release(id).await?;
    let origins: Vec<_> = groups.iter().map(inbox::reference).collect();
    let albums = groups.len();
    let group = if albums == 1 {
        groups.remove(0)
    } else {
        let files = groups.into_iter().flat_map(|group| group.tracks);
        from_tracks(source_dir.to_path_buf(), files.collect())
    };
    if albums > 1 && score_release(&group, &release) < MIN_JOINED_SCORE {
        return Err(DsotError::Import(format!(
            "{} has {albums} albums, but \"{}\" is one release; import their folders one by one",
            source_dir.display(),
            release.title
        )));
    }
    let Some(track_map) = complete_map(&group, &release) else {
        return Err(DsotError::Import(format!(
            "the {} files do not fit the {} tracks of \"{}\"",
            group.tracks.len(),
            release.tracks.len(),
            release.title
        )));
    };
    let source = Source::Release {
        provider: provider.name().to_string(),
        release: Box::new(release),
        score: None,
        track_map,
    };
    Ok((group, origins, source))
}
