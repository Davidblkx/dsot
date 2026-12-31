//! What the mirror is doing, for everybody who wants to watch.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::error::DsotError;
use crate::files::AssetProblem;
use crate::progress::Progress;

/// Result of one sweep.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MirrorReport {
    /// Storages that were looked at.
    pub volumes: Vec<String>,
    /// Files that were copied.
    pub completed: usize,
    /// Files that nothing could provide right now.
    pub skipped: usize,
    pub bytes_transferred: u64,
    /// Names of devices that did not respond.
    pub failed_peers: Vec<String>,
    /// Storages that cannot be filled, and files that could not be stored.
    pub errors: Vec<AssetProblem>,
    /// Ended early, because the network or the settings changed.
    pub stopped: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MirrorStatus {
    /// Storages with `auto_mirror`.
    pub enabled_volumes: Vec<String>,
    pub active: bool,
    pub current_volume: Option<String>,
    /// Files copied by the current sweep. While there is none, by the last one
    /// that copied any: most only find that nothing is missing.
    pub completed: usize,
    /// Files that the enabled storages lack in total.
    pub pending: usize,
    pub failed_peers: Vec<String>,
    /// Problems of the current sweep, or of the last one.
    pub errors: Vec<AssetProblem>,
    pub bytes_transferred: u64,
    /// When the last sweep ended.
    pub last_run_ms: Option<i64>,
}

/// Follows sweeps. All clones watch the same ones.
#[derive(Debug, Clone, Default)]
pub struct MirrorMonitor(Arc<Mutex<State>>);

#[derive(Debug, Default)]
struct State {
    report: MirrorReport,
    /// Files and bytes of the last sweep that copied any.
    copied: (usize, u64),
    active: bool,
    last_run_ms: Option<i64>,
    /// Told about the current sweep as well.
    progress: Progress,
}

impl State {
    fn describe(&self) {
        let report = &self.report;
        let mut parts: Vec<String> = report.volumes.last().cloned().into_iter().collect();
        if report.skipped > 0 {
            parts.push(format!("{} not available right now", report.skipped));
        }
        if !report.failed_peers.is_empty() {
            parts.push(format!("offline: {}", report.failed_peers.join(", ")));
        }
        if !report.errors.is_empty() {
            parts.push(format!("{} problems", report.errors.len()));
        }
        self.progress.set_detail(parts.join(" — "));
    }
}

/// Marks the sweep as ended when dropped, however that comes.
pub(super) struct Running(MirrorMonitor);

impl Drop for Running {
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.active = false;
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        state.last_run_ms = now.ok().and_then(|now| i64::try_from(now.as_millis()).ok());
    }
}

impl MirrorMonitor {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tell somebody else about the next sweep, too.
    pub(crate) fn report_to(&self, progress: Progress) {
        self.state().progress = progress;
    }

    pub(super) fn start(&self) -> Running {
        let mut state = self.state();
        state.active = true;
        state.report = MirrorReport::default();
        Running(self.clone())
    }

    fn change(&self, change: impl FnOnce(&mut MirrorReport)) {
        let mut state = self.state();
        change(&mut state.report);
        state.describe();
    }

    pub(super) fn enter(&self, volume: &str) {
        self.change(|report| report.volumes.push(volume.to_string()));
    }

    pub(super) fn completed(&self, bytes: u64) {
        let mut state = self.state();
        state.report.completed += 1;
        state.report.bytes_transferred += bytes;
        state.copied = (state.report.completed, state.report.bytes_transferred);
        state.progress.advance();
        state.progress.add_bytes(bytes);
    }

    pub(super) fn skipped(&self) {
        self.change(|report| report.skipped += 1);
    }

    pub(super) fn failed(&self, item: &str, error: &DsotError) {
        let problem = AssetProblem {
            item: item.to_string(),
            reason: error.to_string(),
        };
        self.change(|report| report.errors.push(problem));
    }

    pub(super) fn lost_peer(&self, name: &str) {
        self.change(|report| report.failed_peers.push(name.to_string()));
    }

    /// Of the current sweep, or of the last one.
    pub fn report(&self) -> MirrorReport {
        self.state().report.clone()
    }

    /// Everything but `enabled_volumes` and `pending`, which depend on the
    /// configuration and the library.
    pub fn status(&self) -> MirrorStatus {
        let state = self.state();
        let report = state.report.clone();
        let (completed, bytes_transferred) = if state.active {
            (report.completed, report.bytes_transferred)
        } else {
            state.copied
        };
        let current = report.volumes.last().filter(|_| state.active);
        MirrorStatus {
            active: state.active,
            current_volume: current.cloned(),
            completed,
            failed_peers: report.failed_peers,
            errors: report.errors,
            bytes_transferred,
            last_run_ms: state.last_run_ms,
            ..Default::default()
        }
    }
}
