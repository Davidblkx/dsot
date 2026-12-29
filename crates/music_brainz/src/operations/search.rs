use crate::error::Result;
use crate::utils::base_url::get_base_url;

/// Trait for search queries, used to build search queries for the MusicBrainz API.
pub trait SearchQuery {
    fn target(&self) -> &'static str;
    fn query_value(&self) -> &str;
    fn limit(&self) -> u32;
    fn offset(&self) -> u32;
}

/// Get the search URL for a given query.
pub fn build_url<T: SearchQuery>(query: &T) -> Result<url::Url> {
    let query_value = urlencoding::encode(query.query_value());

    let url_str = format!(
        "{}/ws/2/{}?query={}&limit={}&offset={}&fmt=json",
        get_base_url(),
        query.target(),
        query_value,
        query.limit(),
        query.offset()
    );

    let url = url::Url::parse(&url_str)?;
    Ok(url)
}

pub async fn execute_search<T: SearchQuery>(query: &T) -> Result<String> {
    log::trace!("Executing search query: {:?}", query.target());
    let url = build_url(query)?;
    let res = crate::utils::http::get_text(url).await?;
    log::trace!("Search completed successfully");

    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummySearch;

    impl SearchQuery for DummySearch {
        fn target(&self) -> &'static str {
            "artist"
        }
        fn query_value(&self) -> &str {
            "artist:Pink Floyd"
        }
        fn limit(&self) -> u32 {
            10
        }
        fn offset(&self) -> u32 {
            0
        }
    }

    #[test]
    fn builds_encoded_search_url() {
        let url = build_url(&DummySearch).unwrap();
        assert_eq!(
            url.as_str(),
            "https://musicbrainz.org/ws/2/artist?query=artist%3APink%20Floyd&limit=10&offset=0&fmt=json"
        );
    }
}
