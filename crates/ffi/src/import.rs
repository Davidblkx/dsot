use dsot_core::app;
use dsot_core::files::importer::{self, ImportStatus};

use crate::app::DsotApp;
use crate::error::Result;
use crate::records::{Problem, count};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImportRequest {
    /// Absolute path of a folder.
    pub path: String,
    /// Managed volume to import into.
    #[uniffi(default = None)]
    pub volume: Option<String>,
    /// Only ask this catalog.
    #[uniffi(default = None)]
    pub provider: Option<String>,
    /// Import everything as this release, like `deezer:302127`.
    #[uniffi(default = None)]
    pub release_ref: Option<String>,
    #[uniffi(default = false)]
    pub dry_run: bool,
    #[uniffi(default = false)]
    pub write_tags: bool,
    /// Trust the tags of the files and do not ask any catalog.
    #[uniffi(default = false)]
    pub as_is: bool,
    /// Delete the original files after they were imported.
    #[uniffi(default = false)]
    pub move_files: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImportedAlbum {
    pub title: String,
    pub artist: Option<String>,
    pub release_id: Option<String>,
    pub file_count: u32,
    /// Files the volume had already.
    pub already_present: u32,
}

impl From<&importer::ImportedAlbum> for ImportedAlbum {
    fn from(album: &importer::ImportedAlbum) -> Self {
        let files = album.files.iter();
        let present = files.filter(|file| file.status == ImportStatus::AlreadyPresent);
        Self {
            title: album.title.clone(),
            artist: album.artist.clone(),
            release_id: album.release_id.map(|id| id.to_string()),
            file_count: count(album.files.len()),
            already_present: count(present.count()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImportReport {
    pub dry_run: bool,
    pub imported: Vec<ImportedAlbum>,
    /// Albums that wait in the inbox, and why.
    pub inbox: Vec<Problem>,
    pub errors: Vec<Problem>,
    /// Ended early, because it was cancelled.
    #[uniffi(default = false)]
    pub stopped: bool,
}

impl From<importer::ImportReport> for ImportReport {
    fn from(report: importer::ImportReport) -> Self {
        let imported = report.imported.iter().map(Into::into).collect();
        let inbox = report.inbox.into_iter().map(|album| Problem {
            item: album.album,
            reason: album.reason,
        });
        let errors = report.imported.into_iter().flat_map(|album| album.errors);
        Self {
            stopped: report.stopped,
            dry_run: report.dry_run,
            imported,
            inbox: inbox.collect(),
            errors: report
                .errors
                .into_iter()
                .chain(errors)
                .map(Into::into)
                .collect(),
        }
    }
}

#[uniffi::export]
impl DsotApp {
    pub fn import_directory(&self, request: ImportRequest) -> Result<ImportReport> {
        let request = app::ImportRequest {
            path: request.path.into(),
            volume: request.volume,
            provider: request.provider,
            release_id: request.release_ref,
            dry_run: request.dry_run,
            write_tags: request.write_tags,
            as_is: request.as_is,
            move_files: request.move_files,
        };
        self.run(self.app.import_directory(request)).map(Into::into)
    }
}
