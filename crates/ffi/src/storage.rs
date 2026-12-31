use dsot_core::app::{self, FileFilter, OrganizeRequest, ScanRequest};
use dsot_core::config::StorageMode;
use dsot_core::files::{self, AssetProblem, ScanError, StorageHealth};

use crate::app::{DsotApp, parse_id};
use crate::error::Result;
use crate::records::{Problem, convert, count};

impl From<ScanError> for Problem {
    fn from(error: ScanError) -> Self {
        Self {
            item: error.path,
            reason: error.error,
        }
    }
}

impl From<AssetProblem> for Problem {
    fn from(AssetProblem { item, reason }: AssetProblem) -> Self {
        Self { item, reason }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct StorageStatus {
    pub name: String,
    /// `local`, `s3`, `cache` or `peers`.
    pub kind: String,
    /// Lower is tried first.
    pub priority: u16,
    /// Whether DSOT may add, rename and tag files.
    pub managed: bool,
    /// Tags are never written into files with a copy here.
    pub no_metadata: bool,
    pub location: Option<String>,
    /// Why it cannot be used; `None` if it can.
    pub unavailable: Option<String>,
    pub file_count: Option<u32>,
    /// Whether it gets a copy of every file.
    pub auto_mirror: bool,
    /// Files it does not have yet, if it does.
    pub mirror_pending: Option<u32>,
}

impl From<files::StorageStatus> for StorageStatus {
    fn from(status: files::StorageStatus) -> Self {
        Self {
            name: status.name,
            kind: status.kind.to_string(),
            priority: status.priority,
            managed: status.mode == StorageMode::Managed,
            no_metadata: status.no_metadata,
            location: status.location,
            unavailable: match status.health {
                StorageHealth::Available => None,
                StorageHealth::Unavailable { reason } => Some(reason),
            },
            file_count: status.file_count.map(count),
            auto_mirror: status.auto_mirror,
            mirror_pending: status.mirror_pending.map(count),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ScanReport {
    pub volumes_scanned: Vec<String>,
    pub volumes_skipped: Vec<Problem>,
    pub scanned: u32,
    pub added: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub pruned: u32,
    pub inbox_queued: u32,
    pub errors: Vec<Problem>,
    /// Ended early, because it was cancelled.
    #[uniffi(default = false)]
    pub stopped: bool,
}

impl From<files::ScanReport> for ScanReport {
    fn from(report: files::ScanReport) -> Self {
        let skipped = report.volumes_skipped.into_iter().map(|skipped| Problem {
            item: skipped.volume,
            reason: skipped.reason,
        });
        Self {
            volumes_scanned: report.volumes_scanned,
            volumes_skipped: skipped.collect(),
            scanned: count(report.scanned),
            added: count(report.added),
            updated: count(report.updated),
            unchanged: count(report.unchanged),
            pruned: count(report.pruned),
            inbox_queued: count(report.inbox_queued),
            errors: convert(report.errors),
            stopped: report.stopped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PlannedMove {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct OrganizeReport {
    pub moved: u32,
    pub unchanged: u32,
    /// Every move that is wanted, also after it was done.
    pub planned: Vec<PlannedMove>,
    /// Files with new tags.
    pub tagged: u32,
    pub errors: Vec<Problem>,
    /// Ended early, because it was cancelled.
    #[uniffi(default = false)]
    pub stopped: bool,
}

impl From<app::OrganizeOutcome> for OrganizeReport {
    fn from(app::OrganizeOutcome { report, tags }: app::OrganizeOutcome) -> Self {
        let tags = tags.unwrap_or_default();
        let planned = report.planned.into_iter().map(|planned| PlannedMove {
            from: planned.from,
            to: planned.to,
        });
        let errors = [report.errors, tags.errors].concat();
        Self {
            moved: count(report.moved),
            unchanged: count(report.unchanged),
            planned: planned.collect(),
            tagged: count(tags.updated),
            errors: convert(errors),
            stopped: report.stopped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FileSummary {
    pub id: String,
    pub title: Option<String>,
    pub codec: String,
    pub byte_size: u64,
    pub duration_ms: Option<u64>,
    /// Names of the volumes of this device that have it.
    pub volumes: Vec<String>,
    pub pinned: bool,
}

impl From<app::FileSummary> for FileSummary {
    fn from(file: app::FileSummary) -> Self {
        Self {
            id: file.asset.id.to_string(),
            title: file.title,
            codec: file.asset.codec.into(),
            byte_size: file.asset.byte_size,
            duration_ms: file.asset.duration_ms,
            volumes: file.volumes,
            pinned: file.pinned,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CacheStats {
    pub files: u32,
    pub bytes: u64,
    pub pinned_bytes: u64,
    pub max_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PruneReport {
    pub evicted: u32,
    pub freed_bytes: u64,
    pub errors: Vec<String>,
}

#[uniffi::export]
impl DsotApp {
    pub fn storage_status(&self) -> Result<Vec<StorageStatus>> {
        self.run(self.app.storage_status()).map(convert)
    }

    /// Scan these local volumes, or all of them.
    #[uniffi::method(default(volumes = [], force_prune = false))]
    pub fn storage_scan(&self, volumes: Vec<String>, force_prune: bool) -> Result<ScanReport> {
        let request = ScanRequest {
            volumes: Some(volumes),
            force_prune,
        };
        self.run(self.app.scan(request)).map(Into::into)
    }

    /// Rename the files of a managed volume after the library.
    #[uniffi::method(default(write_tags = false))]
    pub fn storage_organize(
        &self,
        volume: String,
        dry_run: bool,
        write_tags: bool,
    ) -> Result<OrganizeReport> {
        let request = OrganizeRequest {
            volume,
            dry_run,
            write_tags,
        };
        self.run(self.app.organize(request)).map(Into::into)
    }

    #[uniffi::method(default(volume = None, recording_id = None))]
    pub fn list_files(
        &self,
        volume: Option<String>,
        recording_id: Option<String>,
    ) -> Result<Vec<FileSummary>> {
        let recording_id = recording_id.as_deref().map(parse_id).transpose()?;
        let filter = FileFilter {
            volume,
            recording_id,
        };
        self.run(self.app.files(filter)).map(convert)
    }

    pub fn cache_stats(&self) -> Result<CacheStats> {
        let status = self.run(self.app.cache_status())?;
        Ok(CacheStats {
            files: count(status.files),
            bytes: status.bytes,
            pinned_bytes: status.pinned_bytes,
            max_bytes: status.max_bytes,
        })
    }

    /// Delete downloads until they fit the configured size.
    pub fn cache_prune(&self) -> Result<PruneReport> {
        let report = self.run(self.app.cache_prune(None))?;
        Ok(PruneReport {
            evicted: count(report.evicted),
            freed_bytes: report.freed_bytes,
            errors: report.errors,
        })
    }
}
