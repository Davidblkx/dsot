//! Digital files on this device and in remote storage.
//!
//! Separates musical metadata (`Recording`) from encoded audio content
//! (`AudioAsset`, identified by its BLAKE3 hash) and the places holding a copy:
//! local volumes and the download cache on this device, and paired devices or
//! cloud storage elsewhere (`FileLocation`).

mod backend;
mod cache;
mod fetcher;
mod hash;
mod health;
pub mod layout;
mod local;
mod marker;
mod matcher;
mod probe;
mod remap;
mod s3;
mod scanner;
mod sync_to;
mod volume;

pub use backend::{BoxFuture, FileBackend, LOCAL_KIND};
pub use cache::{BlobCache, BlobWriter, CacheStatus, PruneReport};
pub use fetcher::{Fetched, FileFetcher};
pub use health::StorageHealth;
pub use local::{LocalCopy, LocalStorage};
pub use marker::MARKER_FILE;
pub use probe::{AudioProbe, AudioTags};
pub use remap::remap_local_volume;
pub use s3::{S3Backend, build_s3_backends};
pub use scanner::{ScanError, ScanOptions, ScanReport, SkippedVolume, scan_volumes};
pub use sync_to::{
    AssetProblem, AssetSelector, SyncToOptions, SyncToReport, remove_copy, sync_to_storage,
    upload_asset,
};
pub use volume::LocalVolumeBackend;
