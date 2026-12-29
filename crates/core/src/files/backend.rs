use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use super::{BlobCache, StorageHealth};
use crate::config::StorageMode;
use crate::error::{DsotError, Result};
use crate::model::{AudioAsset, BackendKind};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// `BackendKind::Custom` value of local volumes, which have no synced locations
/// of their own.
pub const LOCAL_KIND: &str = "local";

/// A storage holding copies of assets.
///
/// Copies are addressed by a `locator`: a path relative to a local volume, an
/// object key, or a BLAKE3 hash for peers.
pub trait FileBackend: fmt::Debug + Send + Sync {
    fn kind(&self) -> BackendKind;

    /// Configured name, or the endpoint id of a peer. Matches
    /// `FileLocation::backend_ref`.
    fn name(&self) -> &str;

    /// Lower is tried first.
    fn priority(&self) -> u16;

    fn mode(&self) -> StorageMode;

    fn health(&self) -> BoxFuture<'_, StorageHealth>;

    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<bool>>;

    /// Download into the cache, which verifies the content.
    fn download_to_cache<'a>(
        &'a self,
        asset: &'a AudioAsset,
        locator: &'a str,
        cache: &'a BlobCache,
    ) -> BoxFuture<'a, Result<PathBuf>>;

    /// Store a copy of the file at `path` and return its locator.
    fn upload_from_path<'a>(
        &'a self,
        asset: &'a AudioAsset,
        path: &'a Path,
    ) -> BoxFuture<'a, Result<String>>;

    fn delete<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<()>>;
}

impl dyn FileBackend + '_ {
    pub fn is_local(&self) -> bool {
        self.kind().as_str() == LOCAL_KIND
    }

    pub fn require_managed(&self) -> Result<()> {
        require_managed(self.name(), self.mode())
    }
}

pub(crate) fn require_managed(name: &str, mode: StorageMode) -> Result<()> {
    match mode {
        StorageMode::Managed => Ok(()),
        StorageMode::ReadOnly => Err(DsotError::StorageReadOnly(name.to_string())),
    }
}
