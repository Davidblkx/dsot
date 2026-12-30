//! Audio files, wherever they are.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::App;
use crate::error::Result;
use crate::files::{Fetched, FileBackend, FileFetcher, build_s3_backends};
use crate::model::{AudioAsset, EntityId, FileLocation, LocalFile, Recording};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FileFilter {
    /// Name of a local volume.
    pub volume: Option<String>,
    pub recording_id: Option<EntityId>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileSummary {
    #[serde(flatten)]
    pub asset: AudioAsset,
    /// Of its recording.
    pub title: Option<String>,
    /// Names of the volumes of this device that have it.
    pub volumes: Vec<String>,
    pub pinned: bool,
}

/// A file indexed on this device.
#[derive(Debug, Clone, Serialize)]
pub struct FileCopy {
    #[serde(flatten)]
    pub file: LocalFile,
    /// Only known while the file is available.
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileDetails {
    pub asset: AudioAsset,
    pub title: Option<String>,
    pub pinned: bool,
    pub local_files: Vec<FileCopy>,
    /// Copies on other devices and in the cloud.
    pub locations: Vec<FileLocation>,
}

impl App {
    pub async fn files(&self, filter: FileFilter) -> Result<Vec<FileSummary>> {
        self.library(move |library| {
            let assets: Vec<AudioAsset> = match filter.recording_id {
                Some(id) => {
                    library.require::<Recording>(id)?;
                    library.assets_of(id)?
                }
                None => library.list()?,
            };
            let pins = library.list_pins()?;
            let pins: HashSet<_> = pins.into_iter().map(|pin| pin.asset_id).collect();
            let mut files = Vec::new();
            for asset in assets {
                let copies = library.local_files_by_blake3(&asset.blake3)?;
                let volumes: Vec<_> = copies.into_iter().map(|file| file.volume_name).collect();
                let wanted = filter.volume.as_ref();
                if wanted.is_some_and(|wanted| !volumes.contains(wanted)) {
                    continue;
                }
                files.push(FileSummary {
                    title: library.title_of(&asset)?,
                    pinned: pins.contains(&asset.id),
                    volumes,
                    asset,
                });
            }
            Ok(files)
        })
        .await
    }

    pub async fn file(&self, id: EntityId) -> Result<FileDetails> {
        let (files, mut details) = self
            .library(move |library| {
                let asset: AudioAsset = library.require(id)?;
                let mut locations = library.locations_of(id)?;
                locations.retain(|location| location.holds(&asset.blake3));
                let files = library.local_files_by_blake3(&asset.blake3)?;
                let details = FileDetails {
                    title: library.title_of(&asset)?,
                    pinned: library.is_pinned(id)?,
                    local_files: Vec::new(),
                    locations,
                    asset,
                };
                Ok((files, details))
            })
            .await?;
        let storage = self.state().storage;
        let available = storage.copies(&details.asset.blake3).await?;
        details.local_files = files
            .into_iter()
            .map(|file| {
                let copy = available.iter().find(|copy| copy.file.is_same_place(&file));
                let path = copy.map(|copy| copy.path.clone());
                FileCopy { file, path }
            })
            .collect();
        Ok(details)
    }

    /// Get a local copy from the best available storage.
    pub async fn fetch_file(&self, id: EntityId) -> Result<Fetched> {
        let asset: AudioAsset = self.library(move |library| library.require(id)).await?;
        let storage = self.state().storage;
        let mut backends: Vec<Arc<dyn FileBackend>> = Vec::new();
        if let Some(node) = self.node().await {
            for device in self.devices().await? {
                backends.push(Arc::new(node.peer_backend(device.endpoint_addr()?)));
            }
        }
        for backend in build_s3_backends(storage.config())? {
            backends.push(backend);
        }
        FileFetcher::new(storage, backends).fetch(&asset).await
    }

    /// Keep a file on this device. Without `fetch` it is only marked, for
    /// example while offline.
    pub async fn pin_file(&self, id: EntityId, fetch: bool) -> Result<FileDetails> {
        if fetch {
            self.fetch_file(id).await?;
        }
        self.library(move |library| library.pin_asset(id)).await?;
        self.file(id).await
    }

    pub async fn unpin_file(&self, id: EntityId) -> Result<FileDetails> {
        self.library(move |library| {
            library.require::<AudioAsset>(id)?;
            library.unpin_asset(id)
        })
        .await?;
        self.file(id).await
    }
}
