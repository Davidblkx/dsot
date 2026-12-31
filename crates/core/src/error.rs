mod kind;

use std::path::PathBuf;

use thiserror::Error;

use crate::storage::LocalDataSummary;
use crate::sync::{SyncError, SyncProtocolError};

/// Top-level error type for `dsot-core`.
pub use kind::ErrorKind;

#[derive(Debug, Error)]
pub enum DsotError {
    #[error("the operation was aborted: {0}")]
    Aborted(String),

    #[error("invalid identifier: {0}")]
    InvalidId(String),

    /// A request that makes no sense, whatever the state of the library.
    #[error("{0}")]
    InvalidInput(String),

    #[error("musicbrainz error: {0}")]
    MusicBrainz(#[from] music_brainz::error::MusicBrainzError),

    #[error("MusicBrainz response cannot be imported: {0}")]
    MusicBrainzIncomplete(String),

    #[error("{provider}: {message}")]
    Catalog { provider: String, message: String },

    #[error("GitHub: {0}")]
    GitHub(String),

    // --- Configuration -----------------------------------------------------
    #[error("invalid TOML syntax in {}: {message}", path.display())]
    ConfigSyntax { path: PathBuf, message: String },

    #[error("cannot access config file {}: {source}", path.display())]
    ConfigIo {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("configuration not changed: {0}")]
    ConfigRejected(String),

    #[error("failed to load configuration: {0}")]
    ConfigLoad(String),

    // --- Storage -----------------------------------------------------------
    #[error("storage error: {0}")]
    Storage(#[from] rusqlite::Error),

    #[error("I/O error on {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("data directory {} is in use by another DSOT process", path.display())]
    DataDirLocked { path: PathBuf },

    #[error("database schema version {found} is newer than this binary supports ({supported})")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },

    #[error("database metadata is corrupted: {0}")]
    CorruptMetadata(String),

    #[error("store lock was poisoned by a panicking thread")]
    StorePoisoned,

    #[error("{entity} {id} was not found")]
    NotFound { entity: &'static str, id: String },

    #[error("value for {table}.{column} is too large to sync ({size} bytes, limit {limit})")]
    ValueTooLarge {
        table: String,
        column: String,
        size: usize,
        limit: usize,
    },

    /// Joining needs a confirmation, as it replaces the library on this device.
    #[error(
        "this device already has a library of its own; joining another one replaces it, \
         but never deletes audio files"
    )]
    LibraryNotEmpty {
        local: uuid::Uuid,
        remote: uuid::Uuid,
        summary: LocalDataSummary,
    },

    // --- Files -------------------------------------------------------------
    #[error("\"{0}\" is not a BLAKE3 hash")]
    InvalidHash(String),

    #[error("content does not match its hash (expected {expected}, got {actual})")]
    HashMismatch { expected: String, actual: String },

    #[error("no copy of {blake3} is available: {reason}")]
    BlobNotAvailable { blake3: String, reason: String },

    #[error("storage \"{0}\" is read-only")]
    StorageReadOnly(String),

    #[error("storage \"{0}\" does not allow writing tags (`no_metadata`)")]
    StorageNoMetadata(String),

    #[error("cannot import: {0}")]
    Import(String),

    #[error("cannot write tags to {}: {message}", path.display())]
    TagWrite { path: PathBuf, message: String },

    #[error("storage \"{name}\" is unavailable: {reason}")]
    StorageUnavailable { name: String, reason: String },

    #[error("volume \"{volume}\" has id {expected}, but this location belongs to volume {found}")]
    VolumeMarkerMismatch {
        volume: String,
        expected: uuid::Uuid,
        found: uuid::Uuid,
    },

    #[error("no storage named \"{0}\" is configured")]
    BackendNotConfigured(String),

    #[error("storage \"{name}\": {message}")]
    Backend { name: String, message: String },

    #[error("cannot read audio file: {0}")]
    InvalidAudio(String),

    #[error("{0}")]
    Playback(String),

    // --- Sync --------------------------------------------------------------
    #[error(transparent)]
    Sync(#[from] SyncError),

    #[error("sync refused: {0}")]
    SyncProtocol(#[from] SyncProtocolError),

    // --- Networking --------------------------------------------------------
    #[error("{0}")]
    Offline(String),

    #[error("network error: {0}")]
    Network(String),

    #[error("peer rejected the connection: devices are not paired (peer {0})")]
    UnauthorizedPeer(String),

    #[error("invalid pairing ticket: {0}")]
    InvalidPairingTicket(String),

    #[error("pairing rejected: {0}")]
    PairingRejected(String),

    #[error("network frame of {size} bytes exceeds the {limit} byte limit")]
    FrameTooLarge { size: usize, limit: usize },

    #[error("invalid device key in {}: {message}", path.display())]
    InvalidDeviceKey { path: PathBuf, message: String },
}

impl DsotError {
    /// Attach a path to an I/O error.
    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}

pub type Result<T> = std::result::Result<T, DsotError>;
