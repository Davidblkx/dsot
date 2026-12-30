use dsot_core::app::LocalDataSummary;
use dsot_core::{DsotError, ErrorKind};
use serde::Serialize;

pub type CommandResult<T> = Result<T, CommandError>;

/// The same as the errors of the HTTP API.
#[derive(Debug, Serialize)]
pub struct CommandError {
    status: u16,
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<LocalDataSummary>,
}

impl CommandError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            status: kind.status(),
            code: kind.code(),
            message: message.into(),
            details: None,
        }
    }
}

impl From<DsotError> for CommandError {
    fn from(error: DsotError) -> Self {
        let message = match &error {
            DsotError::DataDirLocked { path } => format!(
                "Another DSOT process, such as `dsot serve`, is using {}. Stop it and try again.",
                path.display()
            ),
            other => other.to_string(),
        };
        Self {
            code: error.code(),
            details: error.local_data().copied(),
            ..Self::new(error.kind(), message)
        }
    }
}

impl From<tauri::Error> for CommandError {
    fn from(error: tauri::Error) -> Self {
        Self::new(ErrorKind::Internal, error.to_string())
    }
}
