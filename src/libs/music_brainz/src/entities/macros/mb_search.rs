macro_rules! mb_search {
    ($name:ident {
        name = $schema_name:expr,
        search_name = $search_result:ident,
        $(search_alias = $search_alias:expr,)?
        props = {$($prop_search:ident: $comment_search:expr),*}
    }) => {
        paste::paste! {
            #[derive(Clone, Debug, serde::Deserialize)]
            pub struct [< $name SearchResult>] {
                pub created: String,
                pub count: u32,
                pub offset: u32,
                $(#[serde(alias = $search_alias)])?
                pub $search_result: Vec<$name>,
            }

            #[derive(Clone, Debug)]
            pub struct [< $name Search>] {
                pub query: String,
                pub limit: u32,
                pub offset: u32,
            }

            impl crate::operations::search::SearchQuery for [< $name Search>] {
                fn target(&self) -> &'static str {
                    $schema_name
                }

                fn query_value(&self) -> &str {
                    &self.query
                }

                fn limit(&self) -> u32 {
                    self.limit
                }

                fn offset(&self) -> u32 {
                    self.offset
                }
            }

            impl [< $name Search>] {
                pub fn for_query(value: &str) -> Self {
                    Self {
                        query: value.to_string(),
                        limit: 25,
                        offset: 0,
                    }
                }

                pub async fn execute(&self) -> crate::error::Result<[< $name SearchResult>]> {
                    let json_src: String = crate::operations::search::execute_search(self).await?;
                    let json: [< $name SearchResult>] = crate::utils::safe_parse_json::parse(json_src)?;
                    Ok(json)
                }

                pub fn get_url(&self) -> crate::error::Result<url::Url> {
                    crate::operations::search::build_url(self)
                }
            }

            #[derive(Clone, Debug)]
            pub struct [< $name Search Builder>] {
                parts: Vec<String>,
                limit: u32,
            }

            impl $name {
                pub fn search() -> [< $name Search Builder>] {
                    [< $name Search Builder>]::new()
                }
            }

            impl Default for [< $name Search Builder>] {
                fn default() -> Self {
                    Self::new()
                }
            }

            impl [< $name Search Builder>] {
                pub fn new() -> Self {
                    Self {
                        parts: Vec::new(),
                        limit: 25,
                    }
                }

                pub fn begin_group(&mut self) -> &mut Self {
                    self.parts.push("(".to_string());
                    self
                }

                pub fn end_group(&mut self) -> &mut Self {
                    self.parts.push(")".to_string());
                    self
                }

                pub fn and(&mut self) -> &mut Self {
                    self.parts.push(" AND ".to_string());
                    self
                }

                pub fn or(&mut self) -> &mut Self {
                    self.parts.push(" OR ".to_string());
                    self
                }

                pub fn not(&mut self) -> &mut Self {
                    self.parts.push(" NOT ".to_string());
                    self
                }

                pub fn limit(&mut self, limit: u32) -> &mut Self {
                    self.limit = limit;
                    self
                }

                pub fn build(&self) -> [< $name Search>] {
                    let mut query = [< $name Search>]::for_query(&self.parts.join(""));
                    query.limit = self.limit;
                    query
                }

                $(
                    #[doc = $comment_search]
                    pub fn $prop_search(&mut self, $prop_search: &str) -> &mut Self {
                        let prop_value = crate::utils::lucene::escape_value($prop_search);
                        let value = format!("{}:{}", stringify!($prop_search), prop_value);
                        self.parts.push(value);
                        self
                    }
                )*
            }
        }
    };
}
