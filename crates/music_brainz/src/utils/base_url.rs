use std::sync::OnceLock;

use crate::error::{MusicBrainzError, Result};

const DEFAULT_BASE_URL: &str = "https://musicbrainz.org";

static BASE_URL: OnceLock<String> = OnceLock::new();

/// Use another server with the MusicBrainz API, such as a mirror.
///
/// It must be called before making any request, at most once.
pub fn init_base_url(url: &str) -> Result<()> {
    let url = normalize(url)?;
    BASE_URL
        .set(url)
        .map_err(|_| MusicBrainzError::BaseUrlAlreadyInitialized)
}

/// Base URL without a trailing slash.
pub(crate) fn get_base_url() -> &'static str {
    BASE_URL.get().map_or(DEFAULT_BASE_URL, String::as_str)
}

fn normalize(url: &str) -> Result<String> {
    let parsed = url::Url::parse(url)?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.query().is_some() {
        return Err(MusicBrainzError::InvalidBaseUrl(url.to_string()));
    }
    Ok(parsed.as_str().trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_urls_are_checked_and_have_no_trailing_slash() {
        assert_eq!(
            normalize("http://localhost:5000/").unwrap(),
            "http://localhost:5000"
        );
        assert_eq!(
            normalize("https://example.org/mb").unwrap(),
            "https://example.org/mb"
        );
        for invalid in ["localhost", "ftp://example.org", "https://example.org/?a=b"] {
            assert!(normalize(invalid).is_err(), "{invalid}");
        }
    }
}
