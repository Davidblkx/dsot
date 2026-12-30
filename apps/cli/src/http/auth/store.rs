//! `http_auth.json`, shared by the server and the command line.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{AuthError, Result};

const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthFile {
    pub version: u32,
    /// Argon2id hash in PHC format.
    pub password_hash: Option<String>,
    pub api_tokens: Vec<StoredApiToken>,
}

impl Default for AuthFile {
    fn default() -> Self {
        Self {
            version: VERSION,
            password_hash: None,
            api_tokens: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredApiToken {
    pub id: Uuid,
    pub name: String,
    /// BLAKE3 hash in lowercase hexadecimal digits.
    pub hash: String,
    pub created_at_ms: i64,
    pub last_used_ms: Option<i64>,
}

/// Read again for every use, so that changes by another process count at once.
pub(super) struct AuthStore {
    path: PathBuf,
}

impl AuthStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("http_auth.json"),
        }
    }

    fn io(&self) -> impl Fn(std::io::Error) -> AuthError + '_ {
        |source| AuthError::Io {
            path: self.path.clone(),
            source,
        }
    }

    /// A damaged file is an error: it must not look like nothing is set.
    pub fn load(&self) -> Result<AuthFile> {
        let damaged = |message: String| AuthError::Damaged {
            path: self.path.clone(),
            message,
        };
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(AuthFile::default()),
            Err(error) => return Err(self.io()(error)),
        };
        let file: AuthFile = serde_json::from_str(&text).map_err(|e| damaged(e.to_string()))?;
        if file.version != VERSION {
            return Err(damaged(format!("unknown version {}", file.version)));
        }
        Ok(file)
    }

    /// Change the file while no other process does.
    pub fn update<R>(&self, change: impl FnOnce(&mut AuthFile) -> Result<R>) -> Result<R> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(self.io())?;
        }
        let lock = File::create(self.path.with_extension("lock")).map_err(self.io())?;
        lock.lock().map_err(self.io())?; // until `lock` is dropped
        let mut file = self.load()?;
        let result = change(&mut file)?;
        let text = serde_json::to_string_pretty(&file);
        let text = text.map_err(|error| self.io()(error.into()))?;
        self.replace(&text).map_err(self.io())?;
        Ok(result)
    }

    fn replace(&self, text: &str) -> std::io::Result<()> {
        let temp = self.path.with_extension(format!("{}.tmp", Uuid::new_v4()));
        let write = || {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let mut file = options.open(&temp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&temp, &self.path)
        };
        let result = write();
        if result.is_err() {
            let _ = fs::remove_file(&temp); // may not exist
        }
        result
    }
}
