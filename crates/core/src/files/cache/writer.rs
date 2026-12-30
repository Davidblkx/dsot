//! Downloads that are not complete yet.

use std::fs;
use std::path::PathBuf;

use tokio::io::AsyncWriteExt;

use super::{BlobCache, hash};
use crate::error::{DsotError, Result};

/// Removed when dropped, unless it was moved to its final place.
#[derive(Debug)]
pub(super) struct TempFile(pub(super) PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// An unfinished download. Dropping it discards the data.
#[derive(Debug)]
pub struct BlobWriter {
    pub(super) cache: BlobCache,
    pub(super) blake3: String,
    pub(super) byte_size: u64,
    pub(super) target: PathBuf,
    pub(super) file: tokio::fs::File,
    pub(super) temp: TempFile,
    pub(super) hasher: blake3::Hasher,
    pub(super) written: u64,
}

impl BlobWriter {
    pub async fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.written += bytes.len() as u64;
        if self.written > self.byte_size {
            // Do not let a faulty source fill the disk.
            return Err(DsotError::HashMismatch {
                expected: self.blake3.clone(),
                actual: format!("more than the expected {} bytes", self.byte_size),
            });
        }
        self.cache.limiter.acquire(bytes.len() as u64).await;
        self.hasher.update(bytes);
        self.file
            .write_all(bytes)
            .await
            .map_err(DsotError::io(&self.temp.0))
    }

    /// Verify the content and add it to the cache.
    pub async fn finish(mut self) -> Result<PathBuf> {
        hash::expect(&self.blake3, self.hasher.finalize().to_hex().to_string())?;
        self.file
            .flush()
            .await
            .map_err(DsotError::io(&self.temp.0))?;
        self.file
            .sync_all()
            .await
            .map_err(DsotError::io(&self.temp.0))?;
        if let Some(folder) = self.target.parent() {
            tokio::fs::create_dir_all(folder)
                .await
                .map_err(DsotError::io(folder))?;
        }
        tokio::fs::rename(&self.temp.0, &self.target)
            .await
            .map_err(DsotError::io(&self.target))?;
        self.cache.record(&self.blake3, &self.target).await?;
        Ok(self.target.clone())
    }
}
