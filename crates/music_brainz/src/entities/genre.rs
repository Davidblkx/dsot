use crate::error::Result;

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Genre {
    pub name: String,
    pub count: Option<u32>,
    pub disambiguation: Option<String>,
    pub id: String,
}

mb_lookup! {Genre{
    target = "genre",
    inc =
}}

impl Genre {
    pub fn list() -> GenreListRequest {
        GenreListRequest::default()
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct GenreList {
    pub genres: Vec<Genre>,
    #[serde(alias = "genre-offset")]
    pub offset: u32,
    #[serde(alias = "genre-count")]
    pub count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct GenreListRequest {
    pub offset: Option<u32>,
    pub count: Option<u32>,
}

impl GenreListRequest {
    pub fn limit(&mut self, limit: u32) -> &mut Self {
        self.count = Some(limit);
        self
    }

    pub fn offset(&mut self, offset: u32) -> &mut Self {
        self.offset = Some(offset);
        self
    }

    pub fn build_url(&self) -> Result<url::Url> {
        let base_url = format!(
            "{}/ws/2/genre/all?fmt=json",
            crate::utils::base_url::get_base_url()
        );

        let url_str = match (self.offset, self.count) {
            (Some(offset), Some(count)) => {
                format!("{}&offset={}&limit={}", base_url, offset, count)
            }
            (Some(offset), None) => format!("{}&offset={}", base_url, offset),
            (None, Some(count)) => format!("{}&limit={}", base_url, count),
            _ => base_url,
        };

        let url = url::Url::parse(&url_str)?;
        Ok(url)
    }

    pub async fn execute(&self) -> Result<GenreList> {
        log::trace!("Listing genres");
        let url = self.build_url()?;
        let json_src = crate::utils::http::get_text(url).await?;
        log::trace!("List request completed successfully");
        let res: GenreList = crate::utils::safe_parse_json::parse(json_src)?;
        Ok(res)
    }
}
