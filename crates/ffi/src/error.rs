use dsot_core::{DsotError, ErrorKind};
use thiserror::Error;

use crate::devices::LocalDataSummary;

pub type Result<T> = std::result::Result<T, FfiError>;

/// `reason` is written for people.
#[derive(Debug, Error, uniffi::Error)]
pub enum FfiError {
    #[error("{reason}")]
    InvalidInput { reason: String },
    #[error("{reason}")]
    NotFound { reason: String },
    /// Not possible in the current state.
    #[error("{reason}")]
    Conflict { reason: String },
    /// Pairing would replace the library of this device, which needs a
    /// confirmation.
    #[error("{reason}")]
    LibraryNotEmpty {
        reason: String,
        summary: LocalDataSummary,
    },
    /// Understood, but the content does not allow it.
    #[error("{reason}")]
    Unprocessable { reason: String },
    /// A catalog, bucket or other device failed.
    #[error("{reason}")]
    Upstream { reason: String },
    /// Offline or not mounted. Trying again later can help.
    #[error("{reason}")]
    Unavailable { reason: String },
    #[error("{reason}")]
    Internal { reason: String },
}

impl FfiError {
    pub(crate) fn invalid(error: impl ToString) -> Self {
        let reason = error.to_string();
        Self::InvalidInput { reason }
    }

    pub(crate) fn internal(error: impl ToString) -> Self {
        let reason = error.to_string();
        Self::Internal { reason }
    }
}

impl From<DsotError> for FfiError {
    fn from(error: DsotError) -> Self {
        let reason = error.to_string();
        if let Some(summary) = error.local_data() {
            let summary = (*summary).into();
            return Self::LibraryNotEmpty { reason, summary };
        }
        match error.kind() {
            ErrorKind::InvalidInput => Self::InvalidInput { reason },
            ErrorKind::NotFound => Self::NotFound { reason },
            ErrorKind::Conflict => Self::Conflict { reason },
            ErrorKind::Unprocessable => Self::Unprocessable { reason },
            ErrorKind::Upstream => Self::Upstream { reason },
            ErrorKind::Unavailable => Self::Unavailable { reason },
            ErrorKind::Internal => Self::Internal { reason },
        }
    }
}
