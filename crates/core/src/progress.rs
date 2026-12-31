//! Tells how far long work got, and lets it be cancelled.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;

/// Shared by whoever works and whoever watches. The default one is watched by
/// nobody, for work where it does not matter.
#[derive(Debug, Clone, Default)]
pub struct Progress(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    state: Mutex<ProgressState>,
    cancelled: watch::Sender<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgressState {
    /// Steps that are done.
    pub completed: u64,
    /// All steps, once known.
    pub total: Option<u64>,
    /// What it is doing now, or did.
    pub detail: Option<String>,
    pub bytes: Option<u64>,
}

impl Progress {
    fn lock(&self) -> MutexGuard<'_, ProgressState> {
        let state = self.0.state.lock();
        state.unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self) -> ProgressState {
        self.lock().clone()
    }

    pub fn set_total(&self, total: usize) {
        self.lock().total = Some(total as u64);
    }

    /// There is more to do than known before.
    pub fn add_total(&self, more: usize) {
        let mut state = self.lock();
        state.total = Some(state.total.unwrap_or_default() + more as u64);
    }

    pub fn set_completed(&self, completed: usize) {
        self.lock().completed = completed as u64;
    }

    /// One more step is done.
    pub fn advance(&self) {
        self.lock().completed += 1;
    }

    /// Empty text means that there is nothing to tell.
    pub fn set_detail(&self, detail: impl Into<String>) {
        self.lock().detail = Some(detail.into()).filter(|detail| !detail.is_empty());
    }

    pub fn add_bytes(&self, bytes: u64) {
        let mut state = self.lock();
        state.bytes = Some(state.bytes.unwrap_or_default() + bytes);
    }

    /// Ask to stop as soon as nothing gets broken by it.
    pub fn cancel(&self) {
        self.0.cancelled.send_replace(true);
    }

    pub fn is_cancelled(&self) -> bool {
        *self.0.cancelled.borrow()
    }

    /// Wait until it is cancelled, which may never happen.
    pub async fn cancelled(&self) {
        let mut cancelled = self.0.cancelled.subscribe();
        // The sender lives as long as `self`.
        let _ = cancelled.wait_for(|cancelled| *cancelled).await;
    }
}
