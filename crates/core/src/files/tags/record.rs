//! Keeps the library in line with a file that got new tags.

use crate::error::Result;
use crate::files::local::LocalStorage;
use crate::model::{AudioAsset, BackendKind, EntityId, FileLocation, LocalFile, LocalFileSource};
use crate::storage::LibraryService;

/// Move every entry of the old content on to the new one.
pub(super) fn record(
    storage: &LocalStorage,
    library: &mut LibraryService<'_>,
    old: &str,
    file: &LocalFile,
) -> Result<()> {
    let own = storage.endpoint_id();
    let mut peers = library.locations_by_blake3(old)?;
    peers.retain(|l| l.backend_kind == BackendKind::Peer && l.backend_ref != own);
    let assets = library.assets_by_blake3(old)?;
    for asset in assets.iter().cloned() {
        library.remove_location(asset.id, &BackendKind::Peer, own)?;
        library.put(&AudioAsset {
            blake3: file.blake3.clone(),
            byte_size: file.byte_size,
            ..asset
        })?;
    }
    library.upsert_local_file(file)?;
    storage.update_advertisement(library, &file.blake3)?;

    let others = library.local_files_by_blake3(old)?;
    let has_other_file = others.iter().any(|f| f.source == LocalFileSource::Volume);
    let Some(asset) = assets.into_iter().next() else {
        return Ok(());
    };
    if !has_other_file && peers.is_empty() {
        return Ok(());
    }
    // Files elsewhere still have the old content, which is now an asset of its
    // own so that they stay known.
    let previous = AudioAsset {
        id: EntityId::new(),
        ..asset
    };
    library.put(&previous)?;
    for peer in peers {
        library.delete::<FileLocation>(peer.id)?;
        library.register_location(previous.id, BackendKind::Peer, &peer.backend_ref, old)?;
    }
    storage.update_advertisement(library, old)
}
