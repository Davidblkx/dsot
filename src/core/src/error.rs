use thiserror::Error;

/// Top-level error type for `dsot-core`.
#[derive(Debug, Error)]
pub enum DsotError {
    #[error("invalid identifier: {0}")]
    InvalidId(String),

    #[error("musicbrainz error: {0}")]
    MusicBrainz(#[from] music_brainz::error::MusicBrainzError),
}

pub type Result<T> = std::result::Result<T, DsotError>;
