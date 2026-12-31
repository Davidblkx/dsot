//! What a scan found.

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkippedVolume {
    pub volume: String,
    pub reason: String,
}

/// A file or folder that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanError {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScanReport {
    pub volumes_scanned: Vec<String>,
    pub volumes_skipped: Vec<SkippedVolume>,
    /// Audio files seen.
    pub scanned: usize,
    pub unchanged: usize,
    pub added: usize,
    pub updated: usize,
    /// Files no longer there.
    pub pruned: usize,
    pub inbox_queued: usize,
    pub errors: Vec<ScanError>,
    /// Ended early, because it was cancelled.
    pub stopped: bool,
}

impl ScanReport {
    pub(super) fn error(&mut self, path: &Path, error: impl ToString) {
        self.errors.push(ScanError {
            path: path.display().to_string(),
            error: error.to_string(),
        });
    }

    /// Such as "142 added, 3 updated".
    pub(super) fn summary(&self) -> String {
        let counts = [
            (self.added, "added"),
            (self.updated, "updated"),
            (self.pruned, "removed"),
            (self.errors.len(), "failed"),
        ];
        let counts = counts.iter().filter(|(count, _)| *count > 0);
        let counts: Vec<_> = counts.map(|(n, what)| format!("{n} {what}")).collect();
        if counts.is_empty() {
            return "no changes".to_string();
        }
        counts.join(", ")
    }
}
