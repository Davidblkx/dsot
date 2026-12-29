//! Devices, audio fixtures and fake backends shared by the file tests.

#![allow(
    dead_code,
    reason = "every test binary compiles this module but uses only a part of it"
)]

pub mod audio;
pub mod catalog;
pub mod fake;
pub mod s3;

use std::path::{Path, PathBuf};

use dsot_core::config::{ConfigLoadOptions, DsotConfig, LocalVolumeConfig, StorageMode, load};
use dsot_core::files::{LocalStorage, ScanOptions, ScanReport, scan_volumes};
use dsot_core::model::{AudioAsset, BackendKind, LocalFile};
use dsot_core::network::{DeviceIdentity, open_device};
use dsot_core::storage::{DsotStore, LibraryEntity, SharedStore};
use tempfile::TempDir;

/// A device with a data directory and a managed volume called `music`.
pub struct Device {
    pub dir: TempDir,
    pub identity: DeviceIdentity,
    pub store: SharedStore,
    pub config: DsotConfig,
}

impl Device {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        let options = ConfigLoadOptions {
            data_dir: Some(data_dir.clone()),
            ..Default::default()
        };
        let mut config = load(&options).unwrap().config;
        config.network.relay_enabled = false;
        config.storage.local.clear();
        let (identity, store) = open_device(&data_dir).unwrap();
        let mut device = Self {
            dir,
            identity,
            store: SharedStore::new(store),
            config,
        };
        device.add_volume("music", StorageMode::Managed);
        device
    }

    pub fn add_volume(&mut self, name: &str, mode: StorageMode) -> &mut LocalVolumeConfig {
        let path = self.dir.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        let volume = LocalVolumeConfig::new(path, mode);
        let local = &mut self.config.storage.local;
        local.insert(name.into(), volume);
        local.get_mut(name).unwrap()
    }

    pub fn volume(&self, name: &str) -> PathBuf {
        self.config.storage.local[name].path.clone()
    }

    pub fn data_dir(&self) -> &Path {
        &self.config.data_dir
    }

    pub fn id(&self) -> String {
        self.identity.endpoint_id().to_string()
    }

    /// Reflects the configuration at the time of the call.
    pub fn storage(&self) -> LocalStorage {
        LocalStorage::new(self.store.clone(), self.id(), &self.config)
    }

    pub fn scan(&self) -> ScanReport {
        self.scan_with(ScanOptions::default())
    }

    pub fn scan_with(&self, options: ScanOptions) -> ScanReport {
        scan_volumes(&self.storage(), &[], options).unwrap()
    }

    pub fn with<R>(&self, action: impl FnOnce(&mut DsotStore) -> dsot_core::Result<R>) -> R {
        self.store.with(action).unwrap()
    }

    pub fn list<E: LibraryEntity>(&self) -> Vec<E> {
        self.with(|s| s.library().list())
    }

    pub fn put<E: LibraryEntity>(&self, entity: &E) {
        self.with(|s| s.library().put(entity));
    }

    pub fn root(&self) -> [u8; 32] {
        self.with(|s| s.root_hash())
    }

    pub fn local_files(&self, volume: &str) -> Vec<LocalFile> {
        self.with(|s| s.library().local_files_in_volume(volume))
    }

    /// Paths of the files indexed in a volume, sorted.
    pub fn paths(&self, volume: &str) -> Vec<String> {
        let files = self.local_files(volume).into_iter();
        let mut paths: Vec<_> = files.map(|file| file.rel_path).collect();
        paths.sort();
        paths
    }

    pub fn is_offered(&self, asset: &AudioAsset) -> bool {
        let locations = self.with(|s| s.library().locations_of(asset.id));
        let own = self.id();
        locations
            .iter()
            .any(|l| l.backend_kind == BackendKind::Peer && l.backend_ref == own)
    }

    /// The only asset in the library.
    pub fn asset(&self) -> AudioAsset {
        let mut assets = self.list();
        assert_eq!(assets.len(), 1);
        assets.remove(0)
    }
}
