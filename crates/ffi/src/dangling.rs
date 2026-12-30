use dsot_core::files;

use crate::app::DsotApp;
use crate::error::Result;
use crate::records::{Problem, convert, count};

/// An audio file in a managed volume that the library does not know.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DanglingFile {
    pub volume: String,
    pub relative_path: String,
    pub size_bytes: u64,
}

impl From<files::DanglingFile> for DanglingFile {
    fn from(file: files::DanglingFile) -> Self {
        Self {
            volume: file.volume,
            relative_path: file.relative_path,
            size_bytes: file.size_bytes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DanglingFilesReport {
    pub files: Vec<DanglingFile>,
    pub total_bytes: u64,
    /// Managed volumes that are not available right now.
    pub volumes_skipped: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DeleteDanglingReport {
    pub deleted_count: u32,
    pub freed_bytes: u64,
    /// Files that were left alone, with the reason.
    pub skipped: Vec<String>,
}

#[uniffi::export]
impl DsotApp {
    /// Look in a managed local volume, or in all of them.
    #[uniffi::method(default(volume = None))]
    pub fn find_dangling_files(&self, volume: Option<String>) -> Result<DanglingFilesReport> {
        let report = self.run(self.app.find_dangling_files(volume))?;
        let skipped = report.volumes_skipped.into_iter().map(|skipped| Problem {
            item: skipped.volume,
            reason: skipped.reason,
        });
        Ok(DanglingFilesReport {
            files: convert(report.files),
            total_bytes: report.total_bytes,
            volumes_skipped: skipped.collect(),
        })
    }

    /// Delete these files for good, except for those the library knows by now.
    pub fn delete_dangling_files(&self, files: Vec<DanglingFile>) -> Result<DeleteDanglingReport> {
        let targets = files.into_iter().map(|file| files::DanglingFileRef {
            volume: file.volume,
            relative_path: file.relative_path,
        });
        let report = self.run(self.app.delete_dangling_files(targets.collect()))?;
        Ok(DeleteDanglingReport {
            deleted_count: count(report.deleted_count),
            freed_bytes: report.freed_bytes,
            skipped: report.skipped,
        })
    }
}
