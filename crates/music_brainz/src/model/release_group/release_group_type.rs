#[derive(Debug, Clone, Default, serde::Deserialize)]
pub enum ReleaseGroupType {
    Album,
    Single,
    EP,
    Broadcast,
    Other,
    #[default]
    #[serde(other)]
    Unknown,
}

impl std::fmt::Display for ReleaseGroupType {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ReleaseGroupType::Album => write!(f, "Album"),
            ReleaseGroupType::Single => write!(f, "Single"),
            ReleaseGroupType::EP => write!(f, "EP"),
            ReleaseGroupType::Broadcast => write!(f, "Broadcast"),
            ReleaseGroupType::Other => write!(f, "Other"),
            ReleaseGroupType::Unknown => write!(f, "Unknown"),
        }
    }
}
