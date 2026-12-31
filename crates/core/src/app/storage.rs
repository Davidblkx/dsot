//! Storages, and work on many of their files.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{App, TaskKind, optional};
use crate::config::DEFAULT_VOLUME;
use crate::error::{DsotError, Result};
use crate::files::importer::{
    DEFAULT_MIN_CONFIDENCE, ImportMode, ImportOptions, ImportReport, import_directory_watched,
};
use crate::files::{
    CacheStatus, DanglingFileRef, DanglingFilesReport, DeleteDanglingReport, OrganizeOptions,
    OrganizeReport, PruneReport, ScanOptions, ScanReport, StorageStatus, TagWriteSummary,
    delete_dangling_files, find_dangling_files, organize_volume_watched, scan_volumes_watched,
    storage_status, write_volume_tags_watched,
};
use crate::progress::Progress;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScanRequest {
    /// Names of local volumes; all of them if empty or missing.
    pub volumes: Option<Vec<String>>,
    /// Forget the files of volumes that look like they are not mounted.
    pub force_prune: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OrganizeRequest {
    pub volume: String,
    pub dry_run: bool,
    /// Also write what the library knows into the files.
    pub write_tags: bool,
}

impl Default for OrganizeRequest {
    fn default() -> Self {
        Self {
            volume: DEFAULT_VOLUME.to_string(),
            dry_run: false,
            write_tags: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OrganizeOutcome {
    #[serde(flatten)]
    pub report: OrganizeReport,
    /// Set if tags were written.
    pub tags: Option<TagWriteSummary>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImportRequest {
    /// Folder on the device that runs DSOT.
    pub path: PathBuf,
    /// Managed volume to import into.
    pub volume: Option<String>,
    /// Only ask this catalog.
    pub provider: Option<String>,
    /// Import everything as this release.
    pub release_id: Option<String>,
    pub dry_run: bool,
    pub write_tags: bool,
    /// Trust the tags of the files and do not ask any catalog.
    pub as_is: bool,
    /// Delete the original files after they were imported.
    pub move_files: bool,
}

impl App {
    pub async fn storage_status(&self) -> Result<Vec<StorageStatus>> {
        let state = self.state();
        storage_status(&state.storage, &state.current.config.network).await
    }

    pub async fn scan(&self, request: ScanRequest) -> Result<ScanReport> {
        let storage = self.state().storage;
        let volumes = request.volumes.unwrap_or_default();
        let options = ScanOptions {
            force_prune: request.force_prune,
        };
        let title = match volumes.as_slice() {
            [] => "Scan all storages".to_string(),
            volumes => format!("Scan {}", volumes.join(", ")),
        };
        let task = self.0.tasks.start(TaskKind::Scan, title);
        self.tracked_blocking_job(task, move |progress| {
            scan_volumes_watched(&storage, &volumes, options, progress)
        })
        .await
    }

    pub async fn organize(&self, request: OrganizeRequest) -> Result<OrganizeOutcome> {
        let is_preview = request.dry_run;
        let storage = self.state().storage;
        let title = format!("Organize {}", request.volume);
        let job = move |progress: &Progress| {
            let (volume, options) = (
                &request.volume,
                OrganizeOptions {
                    dry_run: request.dry_run,
                },
            );
            let mut report = organize_volume_watched(&storage, volume, options, progress)?;
            let mut tags = None;
            if request.write_tags && !request.dry_run && !report.stopped {
                progress.set_detail("writing tags");
                tags = Some(write_volume_tags_watched(
                    &storage, volume, false, progress,
                )?);
                report.stopped = progress.is_cancelled();
            }
            Ok(OrganizeOutcome { report, tags })
        };
        if is_preview {
            return self.blocking_job(move || job(&Progress::default())).await;
        }
        let task = self.0.tasks.start(TaskKind::Organize, title);
        self.tracked_blocking_job(task, job).await
    }

    pub async fn import_directory(&self, request: ImportRequest) -> Result<ImportReport> {
        if !request.path.is_absolute() {
            let message = "the folder to import needs an absolute path";
            return Err(DsotError::InvalidInput(message.to_string()));
        }
        let state = self.state();
        let options = ImportOptions {
            target_volume: optional(request.volume).unwrap_or_else(|| DEFAULT_VOLUME.to_string()),
            mode: if request.move_files {
                ImportMode::Move
            } else {
                ImportMode::Copy
            },
            write_tags: request.write_tags,
            dry_run: request.dry_run,
            as_is: request.as_is,
            provider: optional(request.provider),
            explicit_release_id: optional(request.release_id),
            min_confidence: DEFAULT_MIN_CONFIDENCE,
        };
        let folder = request.path.file_name().unwrap_or(request.path.as_os_str());
        let title = format!("Import {}", folder.to_string_lossy());
        let task = self.0.tasks.start(TaskKind::Import, title);
        self.tracked_job(task, |progress| async move {
            let catalogs = (!options.as_is).then_some(&state.catalogs);
            let (storage, path) = (&state.storage, &request.path);
            import_directory_watched(storage, path, catalogs, &options, &progress).await
        })
        .await
    }

    /// Audio files in managed volumes that the library does not know, because
    /// they were not scanned yet or because it does not contain them any more.
    pub async fn find_dangling_files(&self, volume: Option<String>) -> Result<DanglingFilesReport> {
        let storage = self.state().storage;
        let volume = optional(volume);
        self.blocking_job(move || find_dangling_files(&storage, volume.as_deref()))
            .await
    }

    /// Delete files found before, unless the library uses them by now.
    pub async fn delete_dangling_files(
        &self,
        targets: Vec<DanglingFileRef>,
    ) -> Result<DeleteDanglingReport> {
        let storage = self.state().storage;
        self.blocking_job(move || delete_dangling_files(&storage, &targets))
            .await
    }

    pub async fn cache_status(&self) -> Result<CacheStatus> {
        let cache = self.state().storage.cache();
        tokio::task::spawn_blocking(move || cache.status())
            .await
            .map_err(super::aborted)?
    }

    /// Reduce the cache to `max_bytes`, or to its configured size.
    pub async fn cache_prune(&self, max_bytes: Option<u64>) -> Result<PruneReport> {
        let storage = self.state().storage;
        let max_bytes = max_bytes.unwrap_or(storage.config().cache_max_bytes);
        self.blocking_job(move || storage.cache().prune(max_bytes))
            .await
    }
}
