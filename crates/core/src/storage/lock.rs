use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::error::{DsotError, Result};

/// Exclusive ownership of a data directory, released on drop (or by the OS if
/// the process dies).
#[derive(Debug)]
pub struct DataDirLock {
    data_dir: PathBuf,
    _file: File,
}

impl DataDirLock {
    /// Create `data_dir` if needed and lock `<data_dir>/dsot.lock` without
    /// waiting.
    pub fn acquire(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir).map_err(DsotError::io(data_dir))?;
        let path = data_dir.join("dsot.lock");
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(DsotError::io(&path))?;
        match file.try_lock() {
            Ok(()) => Ok(Self {
                data_dir: data_dir.to_path_buf(),
                _file: file,
            }),
            Err(TryLockError::WouldBlock) => Err(DsotError::DataDirLocked {
                path: data_dir.to_path_buf(),
            }),
            Err(TryLockError::Error(source)) => Err(DsotError::Io { path, source }),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
}
