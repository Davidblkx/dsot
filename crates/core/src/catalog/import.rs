//! Looks up a release and saves it.

use serde::Serialize;

use super::{CatalogProvider, save_catalog_release};
use crate::error::Result;
use crate::model::{Artist, Release, ReleaseGroup};
use crate::storage::SharedStore;

/// What became of a release that was looked up and saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportedRelease {
    pub provider: String,
    pub external_id: String,
    pub artist: Artist,
    pub release_group: ReleaseGroup,
    pub release: Release,
    pub track_count: usize,
}

/// Look up a release and add it to the library, or update it.
pub async fn import_release(
    store: &SharedStore,
    provider: &dyn CatalogProvider,
    external_id: &str,
) -> Result<ImportedRelease> {
    let source = provider.lookup_release(external_id).await?;
    let provider = provider.name().to_string();
    store
        .with_async(move |store| {
            let saved = save_catalog_release(&mut store.library(), &provider, &source)?;
            Ok(ImportedRelease {
                provider,
                external_id: source.external_id,
                artist: saved.artist,
                release_group: saved.release_group,
                release: saved.release,
                track_count: saved.tracks.len(),
            })
        })
        .await
}
