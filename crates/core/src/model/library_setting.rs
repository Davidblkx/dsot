//! Settings that all devices share.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::Value;
use uuid::Uuid;

use super::EntityId;

/// Ids of settings are derived from this. It must never change.
const NAMESPACE: Uuid = Uuid::from_u128(0x6f0c_4a52_9d1b_4c1e_8a37_2b5e_d50d_0018);

/// The value of one setting. It can be a credential, so `Debug` hides it.
#[derive(Clone, PartialEq, Eq)]
pub struct LibrarySetting {
    pub id: EntityId,
    /// Dotted path like in `config.toml`.
    pub setting_key: String,
    /// `None` if the setting was unset on purpose.
    pub value_json: Option<String>,
    /// The devices use their own `config.toml` again.
    pub deleted: bool,
}

impl LibrarySetting {
    pub fn new(key: &str, value: Option<&Value>) -> Self {
        Self {
            id: Self::id_for(key),
            setting_key: key.to_string(),
            value_json: value.map(Value::to_string),
            deleted: false,
        }
    }

    /// The same on every device, so that they all write to the same row.
    pub fn id_for(key: &str) -> EntityId {
        EntityId::from_uuid(Uuid::new_v5(&NAMESPACE, key.as_bytes()))
    }
}

impl fmt::Debug for LibrarySetting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LibrarySetting({})", self.setting_key)
    }
}

/// All shared settings by key. Those without a value were unset on purpose.
/// Some are credentials, so `Debug` hides the values.
#[derive(Clone, Default, PartialEq)]
pub struct SyncedSettings(pub BTreeMap<String, Option<Value>>);

impl fmt::Debug for SyncedSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.0.keys()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_the_same_on_every_device_and_version() {
        let id = LibrarySetting::id_for("github.repo");
        assert_eq!(id.to_string(), "74ee4c54-5ec1-561e-a761-0dc7ab1d576b");
        assert_ne!(id, LibrarySetting::id_for("github.token"));
    }

    #[test]
    fn debug_hides_values() {
        let value = Value::from("s3cret");
        let setting = LibrarySetting::new("github.token", Some(&value));
        let all = SyncedSettings([("github.token".to_string(), Some(value))].into());
        let text = format!("{setting:?}{all:?}");
        assert!(text.contains("github.token") && !text.contains("s3cret"));
    }
}
