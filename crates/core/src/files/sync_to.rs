//! Copies of assets on managed storages: local volumes and cloud backends.

mod orphans;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use super::{FileBackend, FileFetcher, LocalStorage};
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, EntityId, FileLocation};
use orphans::delete_orphans;

/// Which assets a storage should hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetSelector {
    All,
    /// Assets pinned on this device.
    Pinned,
    Artist(EntityId),
    Release(EntityId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncToOptions {
    pub selector: AssetSelector,
    /// Remove copies of assets outside the selection.
    pub delete_orphans: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssetProblem {
    /// Asset id or locator.
    pub item: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SyncToReport {
    pub already_present: usize,
    pub copied: usize,
    pub deleted: usize,
    /// Copies outside the selection that were kept because no other copy of
    /// the asset is known.
    pub kept_last_copies: usize,
    /// Assets that could not be read from anywhere.
    pub skipped_unavailable: Vec<AssetProblem>,
    pub errors: Vec<AssetProblem>,
}

/// Store a copy of an asset, fetching it first if necessary. Returns its
/// locator, also when the target already had it.
pub async fn upload_asset(
    fetcher: &FileFetcher,
    target: &dyn FileBackend,
    asset_id: EntityId,
) -> Result<String> {
    require_writable(target).await?;
    let storage = fetcher.storage();
    let asset = require_asset(storage, asset_id).await?;
    if let Some(locator) = find_copy(storage, target, &asset).await? {
        return Ok(locator);
    }
    let source = fetcher.fetch(&asset).await?.path;
    store(storage, target, &asset, &source).await
}

/// Add a file to a storage and remember that it is there.
pub(super) async fn store(
    storage: &LocalStorage,
    target: &dyn FileBackend,
    asset: &AudioAsset,
    source: &Path,
) -> Result<String> {
    let locator = target.upload_from_path(asset, source).await?;
    register(storage, target, asset, &locator).await?;
    Ok(locator)
}

/// Remove every copy of an asset from a storage. The asset itself and its
/// other copies stay.
pub async fn remove_copy(
    storage: &LocalStorage,
    target: &dyn FileBackend,
    asset_id: EntityId,
) -> Result<()> {
    require_writable(target).await?;
    let asset = require_asset(storage, asset_id).await?;
    let locators = known_locators(storage, target, &asset.blake3).await?;
    if locators.is_empty() {
        return Err(DsotError::BlobNotAvailable {
            blake3: asset.blake3,
            reason: format!("storage \"{}\" has no copy", target.name()),
        });
    }
    for locator in locators {
        delete(storage, target, &locator).await?;
    }
    Ok(())
}

/// Make a storage hold the selected assets. Problems with single assets are
/// reported without stopping.
pub async fn sync_to_storage(
    fetcher: &FileFetcher,
    target: &dyn FileBackend,
    options: SyncToOptions,
) -> Result<SyncToReport> {
    require_writable(target).await?;
    let storage = fetcher.storage();
    let selected = select(storage, options.selector).await?;
    let mut report = SyncToReport::default();
    for asset in selected.values() {
        let problem = |error: DsotError| AssetProblem {
            item: asset.id.to_string(),
            reason: error.to_string(),
        };
        match find_copy(storage, target, asset).await {
            Ok(Some(_)) => {
                report.already_present += 1;
                continue;
            }
            Ok(None) => {}
            Err(error) => {
                report.errors.push(problem(error));
                continue;
            }
        }
        let source = match fetcher.fetch(asset).await {
            Ok(fetched) => fetched.path,
            Err(error) => {
                report.skipped_unavailable.push(problem(error));
                continue;
            }
        };
        match store(storage, target, asset, &source).await {
            Ok(_) => report.copied += 1,
            Err(error) => report.errors.push(problem(error)),
        }
    }
    if options.delete_orphans {
        delete_orphans(storage, target, &selected, &mut report).await?;
    }
    Ok(report)
}

pub(super) async fn require_writable(target: &dyn FileBackend) -> Result<()> {
    target.require_managed()?;
    target.health().await.require(target.name())
}

async fn require_asset(storage: &LocalStorage, id: EntityId) -> Result<AudioAsset> {
    storage
        .store()
        .with_async(move |store| store.library().require(id))
        .await
}

/// The selected assets by content, so duplicate entries count once.
async fn select(
    storage: &LocalStorage,
    selector: AssetSelector,
) -> Result<BTreeMap<String, AudioAsset>> {
    let assets = storage
        .store()
        .with_async(move |store| {
            let library = store.library();
            match selector {
                AssetSelector::All => library.list::<AudioAsset>(),
                AssetSelector::Artist(id) => library.assets_of_artist(id),
                AssetSelector::Release(id) => library.assets_of_release(id),
                AssetSelector::Pinned => {
                    let pins = library.list_pins()?;
                    let assets = pins.iter().map(|pin| library.get(pin.asset_id));
                    Ok(assets
                        .collect::<Result<Vec<_>>>()?
                        .into_iter()
                        .flatten()
                        .collect())
                }
            }
        })
        .await?;
    let by_content = assets
        .into_iter()
        .map(|asset| (asset.blake3.clone(), asset));
    Ok(by_content.collect())
}

/// Where the target is believed to hold this content.
async fn known_locators(
    storage: &LocalStorage,
    target: &dyn FileBackend,
    blake3: &str,
) -> Result<BTreeSet<String>> {
    let (is_local, kind) = (target.is_local(), target.kind());
    let (name, blake3) = (target.name().to_string(), blake3.to_string());
    storage
        .store()
        .with_async(move |store| {
            let library = store.library();
            if is_local {
                let files = library.local_files_by_blake3(&blake3)?.into_iter();
                let files = files.filter(|file| file.volume_name == name);
                return Ok(files.map(|file| file.rel_path).collect());
            }
            let locations = library.locations_by_blake3(&blake3)?.into_iter();
            let locations = locations.filter(|l| l.backend_kind == kind && l.backend_ref == name);
            Ok(locations.map(|location| location.locator).collect())
        })
        .await
}

/// A copy that the target confirms to have.
async fn find_copy(
    storage: &LocalStorage,
    target: &dyn FileBackend,
    asset: &AudioAsset,
) -> Result<Option<String>> {
    for locator in known_locators(storage, target, &asset.blake3).await? {
        if target.exists(&locator).await? {
            return Ok(Some(locator));
        }
    }
    Ok(None)
}

/// Tell other devices about a copy in the cloud. Local volumes keep track of
/// their files themselves.
async fn register(
    storage: &LocalStorage,
    target: &dyn FileBackend,
    asset: &AudioAsset,
    locator: &str,
) -> Result<()> {
    if target.is_local() {
        return Ok(());
    }
    let (kind, name) = (target.kind(), target.name().to_string());
    let (id, locator) = (asset.id, locator.to_string());
    storage
        .store()
        .with_async(move |store| {
            let mut library = store.library();
            library.register_location(id, kind, &name, &locator)?;
            Ok(())
        })
        .await
}

/// Delete one copy, and its synced location if it has one.
async fn delete(storage: &LocalStorage, target: &dyn FileBackend, locator: &str) -> Result<()> {
    target.delete(locator).await?;
    if target.is_local() {
        return Ok(());
    }
    let (kind, name, locator) = (
        target.kind(),
        target.name().to_string(),
        locator.to_string(),
    );
    storage
        .store()
        .with_async(move |store| {
            let mut library = store.library();
            for location in library.locations_in(&kind, &name)? {
                if location.locator == locator {
                    library.delete::<FileLocation>(location.id)?;
                }
            }
            Ok(())
        })
        .await
}
