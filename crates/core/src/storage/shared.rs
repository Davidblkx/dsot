use std::sync::{Arc, Mutex};

use super::DsotStore;
use crate::error::{DsotError, Result};

/// Cloneable handle to a store used from several tasks.
///
/// Access is scoped to a closure so the lock is never held across an `await`.
#[derive(Clone)]
pub struct SharedStore(Arc<Mutex<DsotStore>>);

impl SharedStore {
    pub fn new(store: DsotStore) -> Self {
        Self(Arc::new(Mutex::new(store)))
    }

    pub fn with<R>(&self, action: impl FnOnce(&mut DsotStore) -> Result<R>) -> Result<R> {
        let mut store = self.0.lock().map_err(|_| DsotError::StorePoisoned)?;
        action(&mut store)
    }

    /// Run a blocking store operation on Tokio's blocking pool so SQLite I/O
    /// does not stall async network tasks.
    pub async fn with_async<R: Send + 'static>(
        &self,
        action: impl FnOnce(&mut DsotStore) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || store.with(action))
            .await
            .map_err(|_| DsotError::StorePoisoned)?
    }
}

impl std::fmt::Debug for SharedStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SharedStore")
    }
}
