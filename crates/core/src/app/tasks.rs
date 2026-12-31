//! Long work that can be watched and cancelled. Only kept in memory.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use super::{App, aborted};
use crate::error::{DsotError, Result};
use crate::network::NetworkSyncReport;
use crate::progress::Progress;

/// Finished tasks that are remembered.
const MAX_FINISHED: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    Sync,
    Scan,
    Mirror,
    Import,
    Organize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskInfo {
    /// Not used again until the application restarts.
    pub id: u64,
    pub kind: TaskKind,
    pub title: String,
    pub status: TaskStatus,
    pub completed: u64,
    /// Can grow while it runs. Missing if not known (yet).
    pub total: Option<u64>,
    /// What `completed` and `total` count, such as "files".
    pub unit: String,
    pub detail: Option<String>,
    pub bytes_transferred: Option<u64>,
    /// `false` once it is finished, or about to stop.
    pub cancellable: bool,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    /// Why it failed.
    pub error: Option<String>,
}

/// All clones share the same tasks.
#[derive(Clone, Default)]
pub(super) struct TaskRegistry(Arc<Mutex<Tasks>>);

#[derive(Default)]
struct Tasks {
    last_id: u64,
    /// The latest one first.
    active: VecDeque<(TaskInfo, Progress)>,
    /// The latest one first.
    finished: VecDeque<TaskInfo>,
}

/// A running task. It counts as interrupted if this is dropped before the
/// result is known, however that comes.
pub(super) struct TaskHandle {
    registry: TaskRegistry,
    id: u64,
    progress: Progress,
}

impl TaskRegistry {
    fn tasks(&self) -> MutexGuard<'_, Tasks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn start(&self, kind: TaskKind, title: impl Into<String>) -> TaskHandle {
        let progress = Progress::default();
        let mut tasks = self.tasks();
        tasks.last_id += 1;
        let id = tasks.last_id;
        let info = TaskInfo {
            id,
            kind,
            title: title.into(),
            status: TaskStatus::Running,
            completed: 0,
            total: None,
            unit: match kind {
                TaskKind::Sync => "devices",
                TaskKind::Import => "albums",
                TaskKind::Scan | TaskKind::Mirror | TaskKind::Organize => "files",
            }
            .to_string(),
            detail: None,
            bytes_transferred: None,
            cancellable: true,
            started_at_ms: now_ms(),
            finished_at_ms: None,
            error: None,
        };
        tasks.active.push_front((info, progress.clone()));
        TaskHandle {
            registry: self.clone(),
            id,
            progress,
        }
    }

    fn list(&self) -> Vec<TaskInfo> {
        let tasks = self.tasks();
        let active = tasks.active.iter().map(|(info, progress)| TaskInfo {
            cancellable: !progress.is_cancelled(),
            ..with_progress(info.clone(), progress)
        });
        active.chain(tasks.finished.iter().cloned()).collect()
    }

    fn cancel(&self, id: u64) -> bool {
        let tasks = self.tasks();
        let task = tasks.active.iter().find(|(info, _)| info.id == id);
        if let Some((_, progress)) = task {
            progress.cancel();
        }
        task.is_some()
    }

    fn clear_finished(&self) -> usize {
        std::mem::take(&mut self.tasks().finished).len()
    }

    /// Does nothing if it ended before.
    fn end(&self, id: u64, status: TaskStatus, error: Option<String>) {
        let mut tasks = self.tasks();
        let index = tasks.active.iter().position(|(info, _)| info.id == id);
        let Some((info, progress)) = index.and_then(|index| tasks.active.remove(index)) else {
            return;
        };
        tasks.finished.push_front(TaskInfo {
            status,
            error,
            cancellable: false,
            finished_at_ms: Some(now_ms()),
            ..with_progress(info, &progress)
        });
        tasks.finished.truncate(MAX_FINISHED);
    }
}

impl TaskHandle {
    pub(super) fn progress(&self) -> &Progress {
        &self.progress
    }

    pub(super) fn settle<R>(self, result: &Result<R>) {
        match result {
            _ if self.progress.is_cancelled() => self.cancelled(),
            Ok(_) => self.end(TaskStatus::Completed, None),
            Err(error) => self.fail(error.to_string()),
        }
    }

    /// Other devices are often offline, which is no error of a sync. It did
    /// not achieve anything if that goes for all of them, though.
    pub(super) fn settle_sync(self, result: &Result<NetworkSyncReport>) {
        let Ok(report) = result else {
            return self.settle(result);
        };
        let reached = report.peers_synced;
        self.progress.set_detail(format!(
            "{reached} of {} devices reached, {} changes sent, {} received",
            report.outcomes.len(),
            report.cells_sent,
            report.cells_received
        ));
        match report.outcomes.as_slice() {
            [_, ..] if reached > 0 || report.stopped => self.settle(result),
            [] => self.settle(result),
            [only] => self.fail(only.error.clone().unwrap_or_default()),
            _ => self.fail("no other device can be reached".to_string()),
        }
    }

    pub(super) fn fail(self, error: String) {
        self.end(TaskStatus::Failed, Some(error));
    }

    pub(super) fn cancelled(self) {
        self.end(TaskStatus::Cancelled, None);
    }

    /// It turned out that there was nothing to do.
    pub(super) fn forget(self) {
        let mut tasks = self.registry.tasks();
        tasks.active.retain(|(info, _)| info.id != self.id);
    }

    fn end(&self, status: TaskStatus, error: Option<String>) {
        self.registry.end(self.id, status, error);
    }
}

impl Drop for TaskHandle {
    fn drop(&mut self) {
        if self.progress.is_cancelled() {
            self.end(TaskStatus::Cancelled, None);
        } else {
            self.end(TaskStatus::Failed, Some("it was interrupted".to_string()));
        }
    }
}

fn with_progress(info: TaskInfo, progress: &Progress) -> TaskInfo {
    let state = progress.state();
    TaskInfo {
        completed: state.completed,
        total: state.total,
        detail: state.detail,
        bytes_transferred: state.bytes,
        ..info
    }
}

fn now_ms() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| i64::try_from(now.as_millis()).unwrap_or(i64::MAX))
}

/// What a cancelled task fails with if it did not even begin.
pub(super) fn not_started() -> DsotError {
    DsotError::Aborted("it was cancelled".to_string())
}

impl App {
    /// Running tasks, then those that finished, the latest ones first.
    pub fn tasks(&self) -> Vec<TaskInfo> {
        self.0.tasks.list()
    }

    /// Ask a task to stop. `false` if it is not running (any more).
    pub fn cancel_task(&self, id: u64) -> bool {
        self.0.tasks.cancel(id)
    }

    /// Returns how many tasks were forgotten.
    pub fn clear_finished_tasks(&self) -> usize {
        self.0.tasks.clear_finished()
    }

    /// Like [`Self::job`] for work that shows up as a task, also while it
    /// waits for its turn.
    pub(super) async fn tracked_job<R, F>(
        &self,
        task: TaskHandle,
        job: impl FnOnce(Progress) -> F + Send + 'static,
    ) -> Result<R>
    where
        R: Send + 'static,
        F: Future<Output = Result<R>> + Send + 'static,
    {
        let progress = task.progress().clone();
        if self.0.working.try_lock().is_err() {
            progress.set_detail("waiting for other work");
        }
        let working = tokio::select! {
            working = self.0.working.clone().lock_owned() => working,
            () = progress.cancelled() => return Err(not_started()),
        };
        progress.set_detail("");
        let run = tokio::spawn(async move {
            let _working = working;
            let result = job(progress).await;
            task.settle(&result);
            result
        });
        run.await.map_err(aborted)?
    }

    /// Like [`Self::tracked_job`] for code that blocks.
    pub(super) async fn tracked_blocking_job<R: Send + 'static>(
        &self,
        task: TaskHandle,
        job: impl FnOnce(&Progress) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let job = |progress| async move {
            let run = tokio::task::spawn_blocking(move || job(&progress));
            run.await.map_err(aborted)?
        };
        self.tracked_job(task, job).await
    }
}

#[cfg(test)]
mod tests;
