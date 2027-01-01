//! Maps `DSOT_*` environment variables onto the configuration tree.

use bakunin_config::Value;

use super::extract::{FIELDS, FieldKind};
use super::storage::is_credential_variable;
use super::{ConfigWarning, SYNCED_KEYS};

pub(super) const PREFIX: &str = "DSOT_";

/// Variables that are not settings: the password of the server is kept apart.
const OTHER_VARIABLES: &[&str] = &["DSOT_HTTP_PASSWORD"];

/// `log.level` → `DSOT_LOG_LEVEL`, and for the settings of a single catalog
/// `catalog.discogs.token` → `DSOT_DISCOGS_TOKEN`
fn variable_name(path: &str) -> String {
    let catalog = path.strip_prefix("catalog.");
    let path = catalog.filter(|rest| rest.contains('.')).unwrap_or(path);
    format!("{PREFIX}{}", path.replace('.', "_").to_uppercase())
}

/// Build a nested value tree from `DSOT_*` variables. Unrecognized variables
/// are reported as unknown keys.
pub(super) fn layer(vars: &[(String, String)], warnings: &mut Vec<ConfigWarning>) -> Value {
    let mut root = Value::new_map();
    for (name, value) in vars.iter().filter(|(name, _)| name.starts_with(PREFIX)) {
        match FIELDS.iter().find(|(path, _)| variable_name(path) == *name) {
            Some((path, kind)) => insert(&mut root, path, parse(value, *kind)),
            None if OTHER_VARIABLES.contains(&name.as_str()) => {}
            None if is_credential_variable(name) => {} // applied per backend
            None => warnings.push(ConfigWarning::UnknownKey { key: name.clone() }),
        }
    }
    root
}

/// Shared settings with a variable. An empty one does not count, as container
/// setups often pass on variables that are not set.
pub(super) fn overridden(vars: &[(String, String)]) -> Vec<String> {
    let is_set = |key: &&str| {
        let name = variable_name(key);
        let mut vars = vars.iter();
        vars.any(|(other, value)| *other == name && !value.trim().is_empty())
    };
    let keys = SYNCED_KEYS.into_iter().filter(is_set);
    keys.map(str::to_string).collect()
}

pub(super) fn parse(value: &str, kind: FieldKind) -> Value {
    match kind {
        FieldKind::Bool => match value.trim().to_ascii_lowercase().as_str() {
            "true" | "1" => Value::Boolean(true),
            "false" | "0" => Value::Boolean(false),
            _ => Value::String(value.to_string()),
        },
        FieldKind::Integer => value
            .trim()
            .parse()
            .map_or_else(|_| Value::from(value), Value::Integer),
        FieldKind::List => Value::Array(list(value).into_iter().map(Value::from).collect()),
        FieldKind::Text => Value::from(value),
    }
}

pub(super) fn list(value: &str) -> Vec<&str> {
    let items = value.split(',').map(str::trim);
    items.filter(|item| !item.is_empty()).collect()
}

fn insert(root: &mut Value, path: &str, value: Value) {
    let nested = path.rsplit('.').fold(value, |inner, key| {
        Value::Map([(key.to_string(), inner)].into())
    });
    root.merge(&nested);
}
