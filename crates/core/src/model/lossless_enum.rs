/// Declares a string-backed enum whose unknown values are kept in `Custom`, so
/// values written by newer versions survive a round-trip through older ones.
macro_rules! lossless_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $text:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(from = "String", into = "String")]
        pub enum $name {
            $($(#[$variant_meta])* $variant,)+
            /// Value not known to this version, preserved verbatim.
            Custom(String),
        }

        impl $name {
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $text,)+
                    Self::Custom(value) => value,
                }
            }

            /// Never fails: unknown strings become `Custom`.
            pub fn from_str_lossless(value: &str) -> Self {
                match value {
                    $($text => Self::$variant,)+
                    other => Self::Custom(other.to_string()),
                }
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self::from_str_lossless(&value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.as_str().to_string()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        #[cfg(test)]
        impl $name {
            pub(crate) fn known() -> Vec<Self> {
                vec![$(Self::$variant),+]
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use crate::model::{
        AudioCodec, BackendKind, EntityKind, InboxKind, InboxStatus, LoopMode, ReleaseGroupType,
    };

    macro_rules! assert_lossless {
        ($name:ident) => {
            for value in $name::known() {
                assert!(!matches!(value, $name::Custom(_)));
                assert_eq!($name::from_str_lossless(value.as_str()), value);
            }
            let custom = $name::from_str_lossless("From The Future");
            assert_eq!(custom, $name::Custom("From The Future".into()));
            let json = serde_json::to_string(&custom).unwrap();
            assert_eq!(json, "\"From The Future\"");
            assert_eq!(serde_json::from_str::<$name>(&json).unwrap(), custom);
        };
    }

    #[test]
    fn enums_round_trip_known_and_unknown_values() {
        assert_lossless!(ReleaseGroupType);
        assert_lossless!(InboxKind);
        assert_lossless!(AudioCodec);
        assert_lossless!(BackendKind);
        assert_lossless!(EntityKind);
        assert_lossless!(InboxStatus);
        assert_lossless!(LoopMode);
        assert_eq!(ReleaseGroupType::default(), ReleaseGroupType::Unknown);
        assert_eq!(InboxStatus::default(), InboxStatus::Pending);
    }
}
