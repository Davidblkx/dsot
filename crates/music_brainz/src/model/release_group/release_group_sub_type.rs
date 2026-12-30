#[derive(Debug, Clone, Default, serde::Deserialize)]
pub enum ReleaseGroupSubType {
    Compilation,
    Soundtrack,
    Spokenword,
    Interview,
    Audiobook,
    #[serde(alias = "Audio drama")]
    AudioDrama,
    Live,
    Remix,
    #[serde(alias = "DJ-mix")]
    DjMix,
    #[serde(alias = "Mixtape/Street")]
    MixtapeStreet,
    Demo,
    #[serde(alias = "Field recording")]
    FieldRecording,
    #[default]
    #[serde(other)]
    Unknown,
}

impl std::fmt::Display for ReleaseGroupSubType {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ReleaseGroupSubType::Compilation => write!(f, "Compilation"),
            ReleaseGroupSubType::Soundtrack => write!(f, "Soundtrack"),
            ReleaseGroupSubType::Spokenword => write!(f, "Spokenword"),
            ReleaseGroupSubType::Interview => write!(f, "Interview"),
            ReleaseGroupSubType::Audiobook => write!(f, "Audiobook"),
            ReleaseGroupSubType::AudioDrama => write!(f, "Audio Drama"),
            ReleaseGroupSubType::Live => write!(f, "Live"),
            ReleaseGroupSubType::Remix => write!(f, "Remix"),
            ReleaseGroupSubType::DjMix => write!(f, "DJ-Mix"),
            ReleaseGroupSubType::MixtapeStreet => write!(f, "Mixtape/Street"),
            ReleaseGroupSubType::Demo => write!(f, "Demo"),
            ReleaseGroupSubType::FieldRecording => write!(f, "Field recording"),
            ReleaseGroupSubType::Unknown => write!(f, "Unknown"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::release_group::ReleaseGroupType;

    #[test]
    fn parses_api_names_and_tolerates_unknown_types() {
        let parsed: Vec<ReleaseGroupSubType> =
            serde_json::from_str(r#"["DJ-mix", "Mixtape/Street", "Something new"]"#).unwrap();
        assert!(matches!(
            parsed.as_slice(),
            [
                ReleaseGroupSubType::DjMix,
                ReleaseGroupSubType::MixtapeStreet,
                ReleaseGroupSubType::Unknown
            ]
        ));
        let primary: ReleaseGroupType = serde_json::from_str(r#""Something new""#).unwrap();
        assert!(matches!(primary, ReleaseGroupType::Unknown));
    }
}
