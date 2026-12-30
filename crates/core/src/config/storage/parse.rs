//! Validates the `[storage]` table entry by entry.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use bakunin_config::Value;

use super::{
    CACHE_VOLUME, DEFAULT_VOLUME, LocalVolumeConfig, MAX_MIRROR_CONCURRENT, PEERS_NAME,
    S3BackendConfig, Secret, StorageConfig, StorageMode, credentials,
};
use crate::config::extract::{
    Extractor, boolean, expected, http_url, integer, non_empty_text, path,
};
use crate::config::loader::tree;
use crate::config::{ConfigWarning, DsotConfig};
use crate::files::layout;

pub(in crate::config) fn default_tree(config: &StorageConfig) -> Value {
    tree([
        (
            "cache_max_bytes",
            i64::try_from(config.cache_max_bytes).map_or(Value::None, Value::Integer),
        ),
        (
            "cache_priority",
            Value::Integer(i64::from(config.cache_priority)),
        ),
        (
            "mirror_max_concurrent",
            i64::try_from(config.mirror_max_concurrent).map_or(Value::None, Value::Integer),
        ),
        (
            "mirror_max_bytes_per_sec",
            i64::try_from(config.mirror_max_bytes_per_sec).map_or(Value::None, Value::Integer),
        ),
    ])
}

pub(in crate::config) fn apply(
    config: &mut DsotConfig,
    raw: &Value,
    env: &[(String, String)],
    warnings: &mut Vec<ConfigWarning>,
) {
    let storage = &mut config.storage;
    let section = raw.get("storage");
    let mut fields = Extractor::new(&section, "storage.", warnings);
    fields.set("cache_max_bytes", &mut storage.cache_max_bytes, integer);
    fields.set("cache_priority", &mut storage.cache_priority, integer);
    let concurrent = &mut storage.mirror_max_concurrent;
    fields.set("mirror_max_concurrent", concurrent, mirror_concurrency);
    let speed = &mut storage.mirror_max_bytes_per_sec;
    fields.set("mirror_max_bytes_per_sec", speed, integer);

    for (name, entry) in entries(&section, "local", warnings) {
        if let Some(volume) = local_volume(&name, &entry, warnings) {
            storage.local.insert(name, volume);
        }
    }
    for (name, entry) in entries(&section, "s3", warnings) {
        let key = format!("storage.s3.{name}");
        if name == DEFAULT_VOLUME || storage.local.contains_key(&name) {
            let reason = "a local volume already uses this name".to_string();
            warnings.push(ConfigWarning::InvalidValue { key, reason });
        } else if let Some(backend) = s3_backend(&name, &entry, warnings) {
            storage.s3.insert(name, backend);
        }
    }
    credentials::apply(&mut storage.s3, env, warnings);
}

/// The named tables below `storage.<kind>`, in name order.
fn entries(
    section: &Value,
    kind: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> BTreeMap<String, Value> {
    let map = match section.get(kind) {
        Value::Map(map) => map,
        Value::None => HashMap::new(),
        other => {
            Extractor::new(section, "storage.", warnings)
                .invalid(kind, expected("a table", &other));
            HashMap::new()
        }
    };
    let mut entries = BTreeMap::new();
    for (name, entry) in map {
        let problem = match &entry {
            _ if name == CACHE_VOLUME || name == PEERS_NAME => {
                "this name is reserved by DSOT".to_string()
            }
            Value::Map(_) => {
                entries.insert(name, entry);
                continue;
            }
            other => expected("a table", other),
        };
        Extractor::new(section, "storage.", warnings).invalid(&format!("{kind}.{name}"), problem);
    }
    entries
}

fn local_volume(
    name: &str,
    entry: &Value,
    warnings: &mut Vec<ConfigWarning>,
) -> Option<LocalVolumeConfig> {
    const KEYS: &[&str] = &[
        "path",
        "priority",
        "mode",
        "layout",
        "advertise_to_peers",
        "no_metadata",
        "auto_mirror",
    ];
    let prefix = format!("storage.local.{name}.");
    unknown_keys(entry, KEYS, &prefix, warnings);
    let is_default = name == DEFAULT_VOLUME;
    let mode = if is_default {
        StorageMode::Managed
    } else {
        StorageMode::ReadOnly
    };
    let mut volume = LocalVolumeConfig::new("", mode);
    let mut fields = Extractor::new(entry, &prefix, warnings);
    fields.set("path", &mut volume.path, absolute_path);
    fields.set("priority", &mut volume.priority, integer);
    fields.set("mode", &mut volume.mode, storage_mode);
    fields.set("layout", &mut volume.layout, layout_template);
    fields.set(
        "advertise_to_peers",
        &mut volume.advertise_to_peers,
        boolean,
    );
    volume.no_metadata = false;
    fields.set("no_metadata", &mut volume.no_metadata, boolean);
    volume.no_metadata |= volume.mode == StorageMode::ReadOnly;
    volume.auto_mirror = auto_mirror(&mut fields, volume.mode);
    if volume.path.as_os_str().is_empty() {
        let invalid = !entry.get("path").is_none(); // already reported
        if !is_default && !invalid {
            fields.invalid("path", "a volume needs a path".to_string());
        }
        if !is_default {
            return None;
        }
    }
    Some(volume)
}

fn s3_backend(
    name: &str,
    entry: &Value,
    warnings: &mut Vec<ConfigWarning>,
) -> Option<S3BackendConfig> {
    const KEYS: &[&str] = &[
        "endpoint",
        "region",
        "bucket",
        "prefix",
        "priority",
        "mode",
        "path_style",
        "no_metadata",
        "auto_mirror",
        "access_key_id",
        "secret_access_key",
    ];
    let prefix = format!("storage.s3.{name}.");
    unknown_keys(entry, KEYS, &prefix, warnings);
    let mut backend = S3BackendConfig::new("");
    let mut fields = Extractor::new(entry, &prefix, warnings);
    let mut endpoint_ok = true;
    if !entry.get("endpoint").is_none() {
        fields.set("endpoint", &mut backend.endpoint, |v| http_url(v).map(Some));
        endpoint_ok = backend.endpoint.is_some();
    }
    fields.set("region", &mut backend.region, non_empty_text);
    fields.set("bucket", &mut backend.bucket, non_empty_text);
    fields.set("prefix", &mut backend.prefix, |v| text(v).map(Some));
    fields.set("priority", &mut backend.priority, integer);
    fields.set("mode", &mut backend.mode, storage_mode);
    fields.set("path_style", &mut backend.path_style, boolean);
    fields.set("no_metadata", &mut backend.no_metadata, boolean);
    backend.auto_mirror = auto_mirror(&mut fields, backend.mode);
    fields.set("access_key_id", &mut backend.access_key_id, secret);
    fields.set("secret_access_key", &mut backend.secret_access_key, secret);
    if backend.bucket.is_empty() && entry.get("bucket").is_none() {
        fields.invalid("bucket", "a bucket name is required".to_string());
    }
    // Never talk to AWS when another service was meant.
    (endpoint_ok && !backend.bucket.is_empty()).then_some(backend)
}

/// Mirroring adds files, which read-only storages never allow.
fn auto_mirror(fields: &mut Extractor<'_>, mode: StorageMode) -> bool {
    let mut wanted = false;
    fields.set("auto_mirror", &mut wanted, boolean);
    if wanted && mode == StorageMode::ReadOnly {
        let reason = "only a storage with mode = \"managed\" can mirror the library";
        fields.invalid("auto_mirror", reason.to_string());
        return false;
    }
    wanted
}

fn mirror_concurrency(value: &Value) -> Result<usize, String> {
    let range = 1..=MAX_MIRROR_CONCURRENT;
    let number = integer(value).ok().filter(|number| range.contains(number));
    let what = format!("a whole number from 1 to {MAX_MIRROR_CONCURRENT}");
    number.ok_or_else(|| expected(&what, value))
}

fn unknown_keys(entry: &Value, known: &[&str], prefix: &str, warnings: &mut Vec<ConfigWarning>) {
    let Value::Map(map) = entry else { return };
    let mut unknown: Vec<_> = map
        .keys()
        .filter(|key| !known.contains(&key.as_str()))
        .collect();
    unknown.sort();
    warnings.extend(unknown.into_iter().map(|key| ConfigWarning::UnknownKey {
        key: format!("{prefix}{key}"),
    }));
}

fn absolute_path(value: &Value) -> Result<PathBuf, String> {
    let path = path(value)?;
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(expected("an absolute path", value))
    }
}

fn storage_mode(value: &Value) -> Result<StorageMode, String> {
    let modes = [StorageMode::ReadOnly, StorageMode::Managed];
    modes
        .into_iter()
        .find(|mode| matches!(value, Value::String(text) if text == mode.as_str()))
        .ok_or_else(|| expected("\"read_only\" or \"managed\"", value))
}

fn layout_template(value: &Value) -> Result<String, String> {
    let template = non_empty_text(value)?;
    layout::validate(&template)?;
    Ok(template)
}

fn text(value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        other => Err(expected("a string", other)),
    }
}

/// The value itself must not end up in a warning.
pub(in crate::config) fn secret(value: &Value) -> Result<Option<Secret>, String> {
    match value {
        Value::String(text) if text.is_empty() => Ok(None),
        Value::String(text) => Ok(Some(Secret::new(text.as_str()))),
        _ => Err("expected a string".to_string()),
    }
}
