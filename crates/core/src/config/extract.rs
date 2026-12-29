//! Per-field extraction from the merged configuration tree.

use std::path::PathBuf;

use bakunin_config::Value;

use super::{ConfigWarning, DsotConfig, LogLevel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldKind {
    Text,
    Bool,
    List,
}

/// Every key understood by this version, by dotted path.
pub(super) const FIELDS: &[(&str, FieldKind)] = &[
    ("data_dir", FieldKind::Text),
    ("device.name", FieldKind::Text),
    ("log.level", FieldKind::Text),
    ("log.file", FieldKind::Text),
    ("network.enabled", FieldKind::Bool),
    ("network.lazy", FieldKind::Bool),
    ("network.headless", FieldKind::Bool),
    ("network.relay_enabled", FieldKind::Bool),
    ("network.relay_urls", FieldKind::List),
    ("musicbrainz.contact", FieldKind::Text),
];

/// Overlay every valid field of `config.raw` onto the defaults in `config`.
pub(super) fn apply(config: &mut DsotConfig, warnings: &mut Vec<ConfigWarning>) {
    let raw = config.raw.clone();
    let mut fields = Extractor {
        raw: &raw,
        warnings,
    };

    fields.set("data_dir", &mut config.data_dir, path);
    fields.set("device.name", &mut config.device.name, non_empty_text);
    fields.set("log.level", &mut config.log.level, log_level);
    fields.set("log.file", &mut config.log.file, |v| path(v).map(Some));
    let network = &mut config.network;
    fields.set("network.enabled", &mut network.enabled, boolean);
    fields.set("network.lazy", &mut network.lazy, boolean);
    fields.set("network.headless", &mut network.headless, boolean);
    fields.set("network.relay_enabled", &mut network.relay_enabled, boolean);
    fields.relay_urls(&mut network.relay_urls);
    fields.set(
        "musicbrainz.contact",
        &mut config.musicbrainz.contact,
        |v| non_empty_text(v).map(Some),
    );

    find_unknown_keys(&raw, "", warnings);
}

struct Extractor<'a> {
    raw: &'a Value,
    warnings: &'a mut Vec<ConfigWarning>,
}

impl Extractor<'_> {
    fn lookup(&self, key: &str) -> Value {
        key.split('.')
            .fold(self.raw.clone(), |value, part| value.get(part))
    }

    fn invalid(&mut self, key: &str, reason: String) {
        self.warnings.push(ConfigWarning::InvalidValue {
            key: key.to_string(),
            reason,
        });
    }

    fn set<T>(&mut self, key: &str, target: &mut T, parse: impl Fn(&Value) -> Result<T, String>) {
        let value = self.lookup(key);
        if value.is_none() {
            return;
        }
        match parse(&value) {
            Ok(parsed) => *target = parsed,
            Err(reason) => self.invalid(key, reason),
        }
    }

    /// Invalid entries are skipped individually, keeping the valid ones.
    fn relay_urls(&mut self, target: &mut Vec<String>) {
        const KEY: &str = "network.relay_urls";
        let value = self.lookup(KEY);
        let entries = match value {
            Value::None => return,
            Value::Array(entries) => entries,
            other => return self.invalid(KEY, expected("a list of URLs", &other)),
        };
        for (index, entry) in entries.iter().enumerate() {
            match relay_url(entry) {
                Ok(url) => target.push(url),
                Err(reason) => self.invalid(&format!("{KEY}[{index}]"), reason),
            }
        }
    }
}

fn expected(what: &str, found: &Value) -> String {
    format!("expected {what}, got {}", describe(found))
}

fn describe(value: &Value) -> String {
    match value {
        Value::String(text) => format!("\"{text}\""),
        Value::Map(_) => "a table".to_string(),
        other => other.to_string(),
    }
}

fn non_empty_text(value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Ok(text.clone()),
        other => Err(expected("a non-empty string", other)),
    }
}

fn path(value: &Value) -> Result<PathBuf, String> {
    non_empty_text(value).map(PathBuf::from)
}

fn boolean(value: &Value) -> Result<bool, String> {
    match value {
        Value::Boolean(flag) => Ok(*flag),
        other => Err(expected("true or false", other)),
    }
}

fn log_level(value: &Value) -> Result<LogLevel, String> {
    match value {
        Value::String(text) => text.parse(),
        other => Err(expected("a log level name", other)),
    }
}

fn relay_url(value: &Value) -> Result<String, String> {
    let text = non_empty_text(value)?;
    let url = url::Url::parse(&text).map_err(|e| format!("\"{text}\" is not a valid URL: {e}"))?;
    match url.scheme() {
        "http" | "https" => Ok(text),
        scheme => Err(format!("expected an http(s) URL, got scheme \"{scheme}\"")),
    }
}

fn find_unknown_keys(value: &Value, prefix: &str, warnings: &mut Vec<ConfigWarning>) {
    let Value::Map(map) = value else { return };
    let mut keys: Vec<_> = map.iter().collect();
    keys.sort_by_key(|(key, _)| key.as_str());

    for (key, child) in keys {
        let path = format!("{prefix}{key}");
        let section = format!("{path}.");
        if FIELDS.iter().any(|(field, _)| *field == path) {
            continue;
        }
        let is_section = FIELDS.iter().any(|(field, _)| field.starts_with(&section));
        match child {
            Value::Map(entries) if is_section || !entries.is_empty() => {
                find_unknown_keys(child, &section, warnings);
            }
            other if is_section => warnings.push(ConfigWarning::InvalidValue {
                key: path,
                reason: expected("a table", other),
            }),
            _ => warnings.push(ConfigWarning::UnknownKey { key: path }),
        }
    }
}
