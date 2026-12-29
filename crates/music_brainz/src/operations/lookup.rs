use crate::error::Result;
use crate::utils::base_url::get_base_url;

pub trait EntityLookup {
    fn target(&self) -> &'static str;
    fn mbid(&self) -> &str;
    fn includes(&self) -> &Vec<String>;
}

/// Get the lookup URL for a given entity.
pub fn build_url<T: EntityLookup>(lookup: &T) -> Result<url::Url> {
    let includes = lookup.includes().join("+");
    let url_str = format!(
        "{}/ws/2/{}/{}?inc={}&fmt=json",
        get_base_url(),
        lookup.target(),
        lookup.mbid(),
        includes
    );

    let url = url::Url::parse(&url_str)?;
    Ok(url)
}

pub async fn execute_lookup<T: EntityLookup>(lookup: &T) -> Result<String> {
    log::trace!("Executing lookup query: {:?}", lookup.target());
    let url = build_url(lookup)?;
    let res = crate::utils::http::get_text(url).await?;
    log::trace!("Lookup completed successfully");

    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyLookup {
        mbid: String,
        includes: Vec<String>,
    }

    impl EntityLookup for DummyLookup {
        fn target(&self) -> &'static str {
            "artist"
        }
        fn mbid(&self) -> &str {
            &self.mbid
        }
        fn includes(&self) -> &Vec<String> {
            &self.includes
        }
    }

    #[test]
    fn builds_lookup_url_with_includes() {
        let lookup = DummyLookup {
            mbid: "83d91898-7763-47d7-b03b-b92132375c47".into(),
            includes: vec!["releases".into(), "tags".into()],
        };
        let url = build_url(&lookup).unwrap();
        assert_eq!(
            url.as_str(),
            "https://musicbrainz.org/ws/2/artist/83d91898-7763-47d7-b03b-b92132375c47?inc=releases+tags&fmt=json"
        );
    }
}
