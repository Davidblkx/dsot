//! Errors as `{ "error": { "code": …, "message": … } }`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use dsot_core::DsotError;
use serde_json::json;

use super::auth::AuthError;

pub type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid_input", message)
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "unauthorized", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if self.status.is_server_error() {
            log::warn!("{}", self.message);
        }
        let body = json!({ "error": { "code": self.code, "message": self.message } });
        (self.status, Json(body)).into_response()
    }
}

impl From<DsotError> for ApiError {
    fn from(error: DsotError) -> Self {
        use DsotError as E;
        let (status, code) = match &error {
            E::InvalidInput(_)
            | E::InvalidId(_)
            | E::InvalidHash(_)
            | E::InvalidPairingTicket(_)
            | E::ConfigRejected(_) => (StatusCode::BAD_REQUEST, "invalid_input"),
            E::NotFound { .. } | E::BackendNotConfigured(_) => (StatusCode::NOT_FOUND, "not_found"),
            E::StorageReadOnly(_)
            | E::StorageNoMetadata(_)
            | E::VolumeMarkerMismatch { .. }
            | E::LibraryAlreadyBound { .. }
            | E::PairingRejected(_)
            | E::UnauthorizedPeer(_) => (StatusCode::CONFLICT, "conflict"),
            E::Import(_) | E::ValueTooLarge { .. } | E::InvalidAudio(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "unprocessable")
            }
            E::Catalog { .. }
            | E::MusicBrainz(_)
            | E::MusicBrainzIncomplete(_)
            | E::Network(_)
            | E::Backend { .. }
            | E::Sync(_)
            | E::SyncProtocol(_) => (StatusCode::BAD_GATEWAY, "upstream"),
            E::Offline(_) | E::StorageUnavailable { .. } | E::BlobNotAvailable { .. } => {
                (StatusCode::SERVICE_UNAVAILABLE, "unavailable")
            }
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        };
        Self::new(status, code, error.to_string())
    }
}

impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> Self {
        let (status, code) = match &error {
            AuthError::AlreadyConfigured => (StatusCode::CONFLICT, "already_configured"),
            AuthError::WeakPassword => (StatusCode::BAD_REQUEST, "weak_password"),
            AuthError::InvalidToken(_) => (StatusCode::BAD_REQUEST, "invalid_input"),
            AuthError::Io { .. } | AuthError::Damaged { .. } | AuthError::Crypto(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        };
        Self::new(status, code, error.to_string())
    }
}
