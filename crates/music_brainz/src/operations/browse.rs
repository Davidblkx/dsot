//! Lists entities linked to another one.

use crate::entities::release::Release;
use crate::error::Result;
use crate::utils::base_url::get_base_url;

/// Most releases that MusicBrainz lists at once.
pub const MAX_PAGE: u32 = 100;

/// Some of the releases of a release group.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct ReleasePage {
    /// How many there are on all pages.
    #[serde(rename = "release-count")]
    pub count: u32,
    pub releases: Vec<Release>,
}

fn releases_url(release_group: &str, limit: u32, offset: u32) -> Result<url::Url> {
    let url = format!(
        "{}/ws/2/release?release-group={}&inc=media+labels&limit={limit}&offset={offset}&fmt=json",
        get_base_url(),
        urlencoding::encode(release_group),
    );
    Ok(url::Url::parse(&url)?)
}

impl Release {
    /// The releases of a release group with their labels and media, but
    /// without tracks. They come in no useful order.
    pub async fn browse_release_group(
        release_group: &str,
        limit: u32,
        offset: u32,
    ) -> Result<ReleasePage> {
        let url = releases_url(release_group, limit, offset)?;
        let json = crate::utils::http::get_text(url).await?;
        crate::utils::safe_parse_json::parse(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_url_of_a_page() {
        let url = releases_url("f5093c06-23e3-404f-aeaa-40f72885ee3a", 100, 200).unwrap();
        assert_eq!(
            url.as_str(),
            "https://musicbrainz.org/ws/2/release?release-group=f5093c06-23e3-404f-aeaa-40f72885ee3a&inc=media+labels&limit=100&offset=200&fmt=json"
        );
    }
}
