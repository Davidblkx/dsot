#[derive(Clone, Debug, serde::Deserialize)]
pub struct LabelInfo {
    /// The catalog number assigned by the label.
    #[serde(alias = "catalog-number")]
    pub catalog_number: Option<String>,
    pub label: Option<Label>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
}
