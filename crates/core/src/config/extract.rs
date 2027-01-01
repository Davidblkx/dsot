//! Per-field extraction from the merged configuration tree.

use std::path::PathBuf;

use bakunin_config::Value;

use super::{
    ConfigWarning, DsotConfig, LogLevel, NetworkConfig, catalog, github, http, playback, storage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldKind {
    Text,
    Bool,
    Integer,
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
    ("network.peer_priority", FieldKind::Integer),
    ("network.auto_sync_on_start", FieldKind::Bool),
    ("network.auto_sync_interval_secs", FieldKind::Integer),
    ("network.auto_sync_debounce_secs", FieldKind::Integer),
    ("musicbrainz.contact", FieldKind::Text),
    ("musicbrainz.base_url", FieldKind::Text),
    ("catalog.providers", FieldKind::List),
    ("catalog.deezer.enabled", FieldKind::Bool),
    ("catalog.deezer.base_url", FieldKind::Text),
    ("catalog.discogs.enabled", FieldKind::Bool),
    ("catalog.discogs.token", FieldKind::Text),
    ("catalog.discogs.base_url", FieldKind::Text),
    ("storage.cache_max_bytes", FieldKind::Integer),
    ("storage.cache_priority", FieldKind::Integer),
    ("storage.mirror_max_concurrent", FieldKind::Integer),
    ("storage.mirror_max_bytes_per_sec", FieldKind::Integer),
    ("http.enabled", FieldKind::Bool),
    ("http.bind", FieldKind::Text),
    ("http.auth_required", FieldKind::Bool),
    ("http.secure_cookies", FieldKind::Bool),
    ("http.web_dir", FieldKind::Text),
    ("http.web_release_url", FieldKind::Text),
    ("github.token", FieldKind::Text),
    ("github.repo", FieldKind::Text),
    ("github.default_labels", FieldKind::List),
    ("github.base_url", FieldKind::Text),
    ("playback.queue_prune_min_duration_secs", FieldKind::Integer),
    ("playback.queue_prune_min_tracks", FieldKind::Integer),
    ("playback.queue_max_saved", FieldKind::Integer),
];

/// Tables with user-chosen entry names, validated by [`storage`].
const NAMED_TABLES: &[&str] = &["storage.local", "storage.s3"];

/// Overlay every valid field of `config.raw` onto the defaults in `config`.
pub(super) fn apply(
    config: &mut DsotConfig,
    env: &[(String, String)],
    warnings: &mut Vec<ConfigWarning>,
) {
    let raw = config.raw.0.clone();
    let mut fields = Extractor::new(&raw, "", warnings);

    fields.set("data_dir", &mut config.data_dir, path);
    fields.set("device.name", &mut config.device.name, non_empty_text);
    fields.set("log.level", &mut config.log.level, log_level);
    fields.set("log.file", &mut config.log.file, |v| path(v).map(Some));
    apply_network(&mut fields, &mut config.network);
    apply_shared(config, &raw, warnings);
    storage::apply(config, &raw, env, warnings);
    http::apply(&mut config.http, &raw, warnings);
    find_unknown_keys(&raw, "", warnings);
}

/// The sections with settings that all devices share.
pub(super) fn apply_shared(
    config: &mut DsotConfig,
    raw: &Value,
    warnings: &mut Vec<ConfigWarning>,
) {
    let mut fields = Extractor::new(raw, "", warnings);
    let musicbrainz = &mut config.musicbrainz;
    fields.set("musicbrainz.contact", &mut musicbrainz.contact, |v| {
        non_empty_text(v).map(Some)
    });
    fields.set("musicbrainz.base_url", &mut musicbrainz.base_url, |v| {
        http_url(v).map(Some)
    });
    catalog::apply(&mut config.catalog, raw, warnings);
    github::apply(&mut config.github, raw, warnings);
    playback::apply(&mut config.playback, raw, warnings);
}

fn apply_network(fields: &mut Extractor<'_>, network: &mut NetworkConfig) {
    fields.set("network.enabled", &mut network.enabled, boolean);
    fields.set("network.lazy", &mut network.lazy, boolean);
    fields.set("network.headless", &mut network.headless, boolean);
    fields.set("network.relay_enabled", &mut network.relay_enabled, boolean);
    fields.relay_urls(&mut network.relay_urls);
    fields.set("network.peer_priority", &mut network.peer_priority, integer);
    let on_start = &mut network.auto_sync_on_start;
    fields.set("network.auto_sync_on_start", on_start, boolean);
    let interval = &mut network.auto_sync_interval_secs;
    fields.set("network.auto_sync_interval_secs", interval, integer);
    let debounce = &mut network.auto_sync_debounce_secs;
    fields.set("network.auto_sync_debounce_secs", debounce, integer);
}

pub(super) struct Extractor<'a> {
    raw: &'a Value,
    /// Prepended to keys in warnings.
    prefix: &'a str,
    warnings: &'a mut Vec<ConfigWarning>,
}

impl<'a> Extractor<'a> {
    pub(super) const fn new(
        raw: &'a Value,
        prefix: &'a str,
        warnings: &'a mut Vec<ConfigWarning>,
    ) -> Self {
        Self {
            raw,
            prefix,
            warnings,
        }
    }

    fn lookup(&self, key: &str) -> Value {
        key.split('.')
            .fold(self.raw.clone(), |value, part| value.get(part))
    }

    pub(super) fn invalid(&mut self, key: &str, reason: String) {
        self.warnings.push(ConfigWarning::InvalidValue {
            key: format!("{}{key}", self.prefix),
            reason,
        });
    }

    pub(super) fn set<T>(
        &mut self,
        key: &str,
        target: &mut T,
        parse: impl Fn(&Value) -> Result<T, String>,
    ) {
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
            match http_url(entry) {
                Ok(url) => target.push(url),
                Err(reason) => self.invalid(&format!("{KEY}[{index}]"), reason),
            }
        }
    }
}

pub(super) fn expected(what: &str, found: &Value) -> String {
    format!("expected {what}, got {}", describe(found))
}

fn describe(value: &Value) -> String {
    match value {
        Value::String(text) => format!("\"{text}\""),
        Value::Map(_) => "a table".to_string(),
        other => other.to_string(),
    }
}

pub(super) fn non_empty_text(value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Ok(text.clone()),
        other => Err(expected("a non-empty string", other)),
    }
}

pub(super) fn path(value: &Value) -> Result<PathBuf, String> {
    non_empty_text(value).map(PathBuf::from)
}

/// A whole number in the range of `T`.
pub(super) fn integer<T: TryFrom<i128>>(value: &Value) -> Result<T, String> {
    let number = match value {
        Value::Integer(n) => Some(i128::from(*n)),
        Value::LongInteger(n) => Some(*n),
        Value::UInteger(n) => Some(i128::from(*n)),
        Value::ULongInteger(n) => i128::try_from(*n).ok(),
        _ => None,
    };
    number
        .and_then(|n| T::try_from(n).ok())
        .ok_or_else(|| expected("a whole number within range", value))
}

pub(super) fn boolean(value: &Value) -> Result<bool, String> {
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

pub(super) fn http_url(value: &Value) -> Result<String, String> {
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
        let known = FIELDS.iter().any(|(field, _)| *field == path);
        if known || NAMED_TABLES.contains(&path.as_str()) {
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
