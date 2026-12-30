//! What a storage still lacks.

use crate::config::CACHE_VOLUME;
use crate::error::Result;
use crate::files::LocalStorage;
use crate::model::EntityId;
use crate::storage::{LibraryService, MissingQuery};

/// Assets that a local volume or S3 backend has no copy of, but a volume, a
/// paired device or a backend is known to have. The latest come first.
pub fn missing_assets_for_volume(
    library: &LibraryService<'_>,
    storage: &LocalStorage,
    name: &str,
) -> Result<Vec<(EntityId, String)>> {
    let config = storage.config();
    let others = |names: Vec<&String>| -> Vec<String> {
        let names = names.into_iter().filter(|other| *other != name);
        names.cloned().collect()
    };
    let mut volumes = others(config.local.keys().collect());
    volumes.push(CACHE_VOLUME.to_string());
    let peers = library.peers(storage.endpoint_id())?;
    library.missing_assets(&MissingQuery {
        target: name.to_string(),
        is_local: config.local.contains_key(name),
        volumes,
        peers: peers.into_iter().map(|peer| peer.endpoint_id).collect(),
        s3: others(config.s3.keys().collect()),
    })
}

/// How many files a storage still lacks.
pub fn pending_mirror_count(
    library: &LibraryService<'_>,
    storage: &LocalStorage,
    name: &str,
) -> Result<usize> {
    Ok(missing_assets_for_volume(library, storage, name)?.len())
}
