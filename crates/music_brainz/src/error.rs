use thiserror::Error;

#[derive(Error, Debug)]
pub enum MusicBrainzError {
    #[error("Failed parsing URL: {0}")]
    InvalidURL(#[from] url::ParseError),

    #[error("Request failed: {0}")]
    RequestFailed(#[from] reqwest::Error),

    #[error("MusicBrainz API returned HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },

    #[error("Failed to parse JSON: {0}")]
    JsonError(#[from] serde_json::Error),
    #[error("Failed to map JSON at line {line:?}, column {column:?}: {span:?} ({error:?})")]
    JsonMappingError {
        span: String,
        line: usize,
        column: usize,
        error: String,
    },

    #[error("User agent not initialized, call `init_user_agent` first")]
    UserAgentNotInitialized,
    #[error("User agent already initialized")]
    UserAgentAlreadyInitialized,

    #[error("Not a usable base URL: {0}")]
    InvalidBaseUrl(String),
    #[error("Base URL already initialized")]
    BaseUrlAlreadyInitialized,
}

pub type Result<T> = std::result::Result<T, MusicBrainzError>;
