use super::DsotError;
use crate::storage::LocalDataSummary;

/// What a user interface needs to know about an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    InvalidInput,
    NotFound,
    /// Not possible in the current state.
    Conflict,
    /// Understood, but the content does not allow it.
    Unprocessable,
    /// A catalog, bucket or other device failed.
    Upstream,
    /// Something is offline or not mounted. Trying again later can help.
    Unavailable,
    Internal,
}

impl ErrorKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
            Self::Unprocessable => "unprocessable",
            Self::Upstream => "upstream",
            Self::Unavailable => "unavailable",
            Self::Internal => "internal",
        }
    }

    /// The matching status of HTTP, which all interfaces share.
    pub const fn status(self) -> u16 {
        match self {
            Self::InvalidInput => 400,
            Self::NotFound => 404,
            Self::Conflict => 409,
            Self::Unprocessable => 422,
            Self::Upstream => 502,
            Self::Unavailable => 503,
            Self::Internal => 500,
        }
    }
}

impl DsotError {
    /// Tells apart what interfaces have to react to, else that of the kind.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::LibraryNotEmpty { .. } => "library_not_empty",
            _ => self.kind().code(),
        }
    }

    /// What there is to lose, if this asks for a confirmation.
    pub const fn local_data(&self) -> Option<&LocalDataSummary> {
        match self {
            Self::LibraryNotEmpty { summary, .. } => Some(summary),
            _ => None,
        }
    }

    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::InvalidInput(_)
            | Self::InvalidId(_)
            | Self::InvalidHash(_)
            | Self::InvalidPairingTicket(_)
            | Self::ConfigRejected(_) => ErrorKind::InvalidInput,
            Self::NotFound { .. } | Self::BackendNotConfigured(_) => ErrorKind::NotFound,
            Self::StorageReadOnly(_)
            | Self::StorageNoMetadata(_)
            | Self::VolumeMarkerMismatch { .. }
            | Self::LibraryNotEmpty { .. }
            | Self::PairingRejected(_)
            | Self::UnauthorizedPeer(_) => ErrorKind::Conflict,
            Self::Import(_)
            | Self::ValueTooLarge { .. }
            | Self::InvalidAudio(_)
            | Self::Playback(_) => ErrorKind::Unprocessable,
            Self::Catalog { .. }
            | Self::GitHub(_)
            | Self::MusicBrainz(_)
            | Self::MusicBrainzIncomplete(_)
            | Self::Network(_)
            | Self::Backend { .. }
            | Self::Sync(_)
            | Self::SyncProtocol(_) => ErrorKind::Upstream,
            Self::Offline(_)
            | Self::DataDirLocked { .. }
            | Self::StorageUnavailable { .. }
            | Self::BlobNotAvailable { .. } => ErrorKind::Unavailable,
            _ => ErrorKind::Internal,
        }
    }
}
