use dsot_core::app;

use crate::app::DsotApp;
use crate::records::{convert, count};

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TaskKind {
    Sync,
    Scan,
    Mirror,
    Import,
    Organize,
}

impl From<app::TaskKind> for TaskKind {
    fn from(kind: app::TaskKind) -> Self {
        match kind {
            app::TaskKind::Sync => Self::Sync,
            app::TaskKind::Scan => Self::Scan,
            app::TaskKind::Mirror => Self::Mirror,
            app::TaskKind::Import => Self::Import,
            app::TaskKind::Organize => Self::Organize,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TaskStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl From<app::TaskStatus> for TaskStatus {
    fn from(status: app::TaskStatus) -> Self {
        match status {
            app::TaskStatus::Running => Self::Running,
            app::TaskStatus::Completed => Self::Completed,
            app::TaskStatus::Failed => Self::Failed,
            app::TaskStatus::Cancelled => Self::Cancelled,
        }
    }
}

/// Long work that is running, or finished recently.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaskInfo {
    pub id: u64,
    pub kind: TaskKind,
    pub title: String,
    pub status: TaskStatus,
    pub completed: u64,
    /// Missing if not known (yet).
    pub total: Option<u64>,
    /// What is counted, such as "files".
    pub unit: String,
    pub detail: Option<String>,
    pub bytes_transferred: Option<u64>,
    /// `false` once it is finished, or about to stop.
    pub cancellable: bool,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub error: Option<String>,
}

impl From<app::TaskInfo> for TaskInfo {
    fn from(task: app::TaskInfo) -> Self {
        Self {
            id: task.id,
            kind: task.kind.into(),
            title: task.title,
            status: task.status.into(),
            completed: task.completed,
            total: task.total,
            unit: task.unit,
            detail: task.detail,
            bytes_transferred: task.bytes_transferred,
            cancellable: task.cancellable,
            started_at_ms: task.started_at_ms,
            finished_at_ms: task.finished_at_ms,
            error: task.error,
        }
    }
}

#[uniffi::export]
impl DsotApp {
    /// Running ones, then finished ones, the latest first.
    pub fn tasks(&self) -> Vec<TaskInfo> {
        convert(self.app.tasks())
    }

    /// `false` if it is not running (any more).
    pub fn cancel_task(&self, id: u64) -> bool {
        self.app.cancel_task(id)
    }

    pub fn clear_finished_tasks(&self) -> u32 {
        count(self.app.clear_finished_tasks())
    }
}
