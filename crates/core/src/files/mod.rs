//! Digital files on this device and in remote storage.
//!
//! Separates musical metadata (`Recording`) from encoded audio content
//! (`AudioAsset`, identified by its BLAKE3 hash) and the places holding a copy:
//! local volumes and the download cache on this device, and paired devices or
//! cloud storage elsewhere (`FileLocation`).

mod backend;
mod cache;
mod dangling;
mod fetcher;
mod hash;
mod health;
pub mod importer;
pub mod layout;
mod local;
mod marker;
pub(crate) mod matcher;
mod mirror;
mod naming;
mod organize;
mod placing;
mod probe;
mod remap;
mod s3;
mod scanner;
mod status;
mod sync_to;
mod tags;
mod throttle;
mod volume;

pub use backend::{BoxFuture, FileBackend, LOCAL_KIND};
pub use cache::{BlobCache, BlobWriter, CacheStatus, PruneReport};
pub use dangling::{
    DanglingFile, DanglingFileRef, DanglingFilesReport, DeleteDanglingReport,
    delete_dangling_files, find_dangling_files,
};
pub use fetcher::{Fetched, FileFetcher};
pub use health::StorageHealth;
pub use local::{LocalCopy, LocalStorage};
pub use marker::MARKER_FILE;
pub use mirror::{
    MirrorMonitor, MirrorPeer, MirrorReport, MirrorStatus, mirror_storages, mirror_targets,
    missing_assets_for_volume, pending_mirror_count,
};
pub use organize::{
    OrganizeOptions, OrganizeReport, PlannedMove, organize_volume, organize_volume_watched,
};
pub use probe::{AudioProbe, AudioTags};
pub use remap::remap_local_volume;
pub use s3::{S3Backend, build_s3_backends};
pub use scanner::{
    ScanError, ScanOptions, ScanReport, SkippedVolume, scan_volumes, scan_volumes_watched,
};
pub use status::{StorageStatus, storage_status};
pub use sync_to::{
    AssetProblem, AssetSelector, SyncToOptions, SyncToReport, remove_copy, sync_to_storage,
    upload_asset,
};
pub use tags::{
    CanonicalTags, TagWriteOptions, TagWriteReport, TagWriteStatus, TagWriteSummary,
    write_asset_tags, write_release_tags, write_tags_to_file, write_volume_tags,
    write_volume_tags_watched,
};
pub use throttle::BandwidthLimiter;
pub use volume::LocalVolumeBackend;
