//! Changes settings in `config.toml`, keeping its comments and formatting.

mod apply;
mod document;
mod patch;

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::{ConfigLoadOptions, ConfigLoadResult, ConfigWarning, DEFAULT_CONFIG_TEMPLATE, load};
use crate::error::{DsotError, Result};
use crate::permissions::allow_permission_refusal;
use document::Document;
pub use patch::{
    CatalogPatch, ConfigPatch, DeezerPatch, DevicePatch, DiscogsPatch, GitHubPatch, HttpPatch,
    LocalVolumePatch, LogPatch, MusicBrainzPatch, NetworkPatch, S3BackendPatch, StoragePatch,
};

/// Edits the file with the highest priority: the one given explicitly, else
/// the one of the operating system.
#[derive(Debug, Clone, Copy)]
pub struct ConfigEditor<'a> {
    options: &'a ConfigLoadOptions,
}

impl<'a> ConfigEditor<'a> {
    pub const fn new(options: &'a ConfigLoadOptions) -> Self {
        Self { options }
    }

    /// The file that is edited. `None` on systems without a config folder.
    pub fn path(&self) -> Option<&'a Path> {
        let options = self.options;
        let path = options.config_path.as_ref();
        path.or(options.os_config_path.as_ref())
            .map(PathBuf::as_path)
    }

    /// Change the given settings and load the configuration again. The file is
    /// created if necessary, and left alone if a new value is not valid.
    ///
    /// Environment variables still win over the file.
    pub fn apply(&self, patch: &ConfigPatch) -> Result<ConfigLoadResult> {
        let path = self.path().ok_or_else(|| {
            DsotError::ConfigRejected("this system has no config directory".to_string())
        })?;
        let config_io = |source| DsotError::ConfigIo {
            path: path.to_path_buf(),
            source,
        };
        // Replace the file itself when the path is a symbolic link.
        let (path, text) = match fs::canonicalize(path) {
            Ok(path) => {
                let text = fs::read_to_string(&path).map_err(config_io)?;
                (path, text)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(config_io)?;
                }
                (path.to_path_buf(), DEFAULT_CONFIG_TEMPLATE.to_string())
            }
            Err(error) => return Err(config_io(error)),
        };
        let known = if path.exists() {
            problems(&path)?
        } else {
            Vec::new()
        };
        let mut document = Document::parse(&path, &text)?;
        apply::apply(&mut document, patch)?;
        replace_file(&path, &document.finish(), |candidate| {
            // Problems that were there before must not prevent other changes.
            let mut found = problems(candidate)?.into_iter();
            match found.find(|problem| !known.contains(problem)) {
                Some(problem) => Err(DsotError::ConfigRejected(problem.to_string())),
                None => Ok(()),
            }
        })?;
        load(self.options)
    }
}

/// Invalid values in a file on its own.
fn problems(path: &Path) -> Result<Vec<ConfigWarning>> {
    let options = ConfigLoadOptions {
        config_path: Some(path.to_path_buf()),
        ..Default::default()
    };
    let mut warnings = load(&options)?.warnings;
    warnings.retain(|warning| matches!(warning, ConfigWarning::InvalidValue { .. }));
    Ok(warnings)
}

/// Replace a file atomically if `check` accepts the new one. Permissions are
/// kept if the file system allows it, and new files are private: the file may
/// hold credentials.
pub(crate) fn replace_file(
    path: &Path,
    content: &str,
    check: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let config_io = |source| DsotError::ConfigIo {
        path: path.to_path_buf(),
        source,
    };
    let temp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let write = || {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temp)?;
        match fs::metadata(path) {
            Ok(metadata) => {
                let copied = file.set_permissions(metadata.permissions());
                allow_permission_refusal(path, copied)?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        file.write_all(content.as_bytes())?;
        file.sync_all()
    };
    let result = write()
        .map_err(config_io)
        .and_then(|()| check(&temp))
        .and_then(|()| fs::rename(&temp, path).map_err(config_io));
    if result.is_err() {
        let _ = fs::remove_file(&temp); // may not exist
    }
    result
}

#[cfg(test)]
mod tests;
