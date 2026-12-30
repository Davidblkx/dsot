use dsot_core::app::{MirrorReport, MirrorStatus};

use crate::app::DsotApp;
use crate::error::Result;
use crate::records::{Problem, convert, count};

/// What the copying to storages with `auto_mirror` is doing.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiMirrorStatus {
    /// Storages with `auto_mirror`.
    pub enabled_volumes: Vec<String>,
    pub active: bool,
    pub current_volume: Option<String>,
    /// Files copied by the current run, or by the last one that copied
    /// any.
    pub completed: u32,
    /// Files that the enabled storages lack in total.
    pub pending: u32,
    /// Names of devices that did not respond.
    pub failed_peers: Vec<String>,
    pub errors: Vec<Problem>,
    pub bytes_transferred: u64,
    /// When the last run ended.
    pub last_run_ms: Option<i64>,
}

impl From<MirrorStatus> for FfiMirrorStatus {
    fn from(status: MirrorStatus) -> Self {
        Self {
            enabled_volumes: status.enabled_volumes,
            active: status.active,
            current_volume: status.current_volume,
            completed: count(status.completed),
            pending: count(status.pending),
            failed_peers: status.failed_peers,
            errors: convert(status.errors),
            bytes_transferred: status.bytes_transferred,
            last_run_ms: status.last_run_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiMirrorReport {
    /// Storages that were looked at.
    pub volumes: Vec<String>,
    pub completed: u32,
    /// Files that nothing could provide right now.
    pub skipped: u32,
    pub bytes_transferred: u64,
    pub failed_peers: Vec<String>,
    pub errors: Vec<Problem>,
    /// Ended early, because the network or the settings changed.
    pub stopped: bool,
}

impl From<MirrorReport> for FfiMirrorReport {
    fn from(report: MirrorReport) -> Self {
        Self {
            volumes: report.volumes,
            completed: count(report.completed),
            skipped: count(report.skipped),
            bytes_transferred: report.bytes_transferred,
            failed_peers: report.failed_peers,
            errors: convert(report.errors),
            stopped: report.stopped,
        }
    }
}

#[uniffi::export]
impl DsotApp {
    pub fn mirror_status(&self) -> Result<FfiMirrorStatus> {
        Ok(self.run(self.app.mirror_status())?.into())
    }

    /// Fill a managed storage, or all with `auto_mirror`. Can take very long.
    #[uniffi::method(default(volume = None))]
    pub fn mirror_now(&self, volume: Option<String>) -> Result<FfiMirrorReport> {
        Ok(self.run(self.app.mirror_now(volume))?.into())
    }
}
