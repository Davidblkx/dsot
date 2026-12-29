//! Finds and removes copies outside the selection of a mirror.

use std::collections::{BTreeMap, BTreeSet};

use super::{AssetProblem, SyncToReport, delete};
use crate::error::Result;
use crate::files::{FileBackend, LocalStorage};
use crate::model::{AudioAsset, BackendKind, FileLocation, LocalFileSource};
use crate::storage::LibraryService;

pub(super) async fn delete_orphans(
    storage: &LocalStorage,
    target: &dyn FileBackend,
    selected: &BTreeMap<String, AudioAsset>,
    report: &mut SyncToReport,
) -> Result<()> {
    let selected: BTreeSet<String> = selected.keys().cloned().collect();
    let (is_local, kind) = (target.is_local(), target.kind());
    let (files, name) = (storage.clone(), target.name().to_string());
    let (orphans, kept) = storage
        .store()
        .with_async(move |store| {
            let library = store.library();
            let place = Place {
                storage: &files,
                is_local,
                kind,
                name,
            };
            place.orphans(&library, &selected)
        })
        .await?;
    report.kept_last_copies = kept;
    for locator in orphans {
        match delete(storage, target, &locator).await {
            Ok(()) => report.deleted += 1,
            Err(error) => report.errors.push(AssetProblem {
                item: locator,
                reason: error.to_string(),
            }),
        }
    }
    Ok(())
}

/// The target of a mirror, as seen by the library.
struct Place<'a> {
    storage: &'a LocalStorage,
    is_local: bool,
    kind: BackendKind,
    name: String,
}

impl Place<'_> {
    /// Locators to delete, and the number of last copies to keep instead.
    fn orphans(
        &self,
        library: &LibraryService<'_>,
        selected: &BTreeSet<String>,
    ) -> Result<(BTreeSet<String>, usize)> {
        let mut wanted = BTreeSet::new();
        let mut orphans = BTreeSet::new();
        let mut last_copies = BTreeSet::new();
        for (locator, blake3) in self.copies(library)? {
            match blake3 {
                Some(blake3) if selected.contains(&blake3) => wanted.insert(locator),
                Some(blake3) if !self.has_other_copy(library, &blake3)? => {
                    last_copies.insert(locator)
                }
                _ => orphans.insert(locator),
            };
        }
        // Duplicate entries of an asset can share an object.
        orphans.retain(|locator| !wanted.contains(locator) && !last_copies.contains(locator));
        Ok((orphans, last_copies.difference(&wanted).count()))
    }

    /// Every known copy with its content, or `None` if its asset was deleted
    /// from the library.
    fn copies(&self, library: &LibraryService<'_>) -> Result<Vec<(String, Option<String>)>> {
        if self.is_local {
            let files = library.local_files_in_volume(&self.name)?.into_iter();
            return files
                .map(|file| {
                    let is_known = library.find_asset_by_blake3(&file.blake3)?.is_some();
                    Ok((file.rel_path, is_known.then_some(file.blake3)))
                })
                .collect();
        }
        let locations = library.locations_in(&self.kind, &self.name)?.into_iter();
        locations
            .map(|location| {
                let content = self.content_at(library, &location)?;
                Ok((location.locator, content))
            })
            .collect()
    }

    fn content_at(
        &self,
        library: &LibraryService<'_>,
        location: &FileLocation,
    ) -> Result<Option<String>> {
        let Some(asset) = library.get::<AudioAsset>(location.asset_id)? else {
            return Ok(None);
        };
        let Some(old) = location.content().filter(|old| *old != asset.blake3) else {
            return Ok(Some(asset.blake3));
        };
        // The asset got new tags since. The old version can go once the new
        // one is here, unless it became an asset of its own.
        let current = library.locations_by_blake3(&asset.blake3)?;
        let is_replaced = current
            .iter()
            .any(|l| l.backend_kind == self.kind && l.backend_ref == self.name);
        let is_known = library.find_asset_by_blake3(old)?.is_some();
        Ok((is_known || !is_replaced).then(|| old.to_string()))
    }

    /// Whether the content is safely stored elsewhere. The cache does not
    /// count, as its files can be evicted.
    fn has_other_copy(&self, library: &LibraryService<'_>, blake3: &str) -> Result<bool> {
        for file in library.local_files_by_blake3(blake3)? {
            let is_target = self.is_local && file.volume_name == self.name;
            let is_volume = file.source == LocalFileSource::Volume
                && self.storage.volume(&file.volume_name).is_ok();
            if is_volume && !is_target && self.storage.open(library, file)?.is_some() {
                return Ok(true);
            }
        }
        let own = self.storage.endpoint_id();
        let locations = library.locations_by_blake3(blake3)?;
        Ok(locations.iter().any(|location| {
            let is_target = location.backend_kind == self.kind && location.backend_ref == self.name;
            let is_own = location.backend_kind == BackendKind::Peer && location.backend_ref == own;
            !is_target && !is_own
        }))
    }
}
