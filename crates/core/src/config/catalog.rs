//! `[catalog]`: where albums are looked up.

use bakunin_config::Value;
use serde::Serialize;

use super::extract::{Extractor, boolean, expected, http_url, non_empty_text};
use super::loader::tree;
use super::storage::secret;
use super::{ConfigWarning, Secret};
use crate::catalog::{DEEZER, DISCOGS, MUSICBRAINZ};

const KNOWN_PROVIDERS: [&str; 3] = [DEEZER, MUSICBRAINZ, DISCOGS];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CatalogConfig {
    /// Names of the catalogs to try for an album, in this order.
    pub providers: Vec<String>,
    pub deezer: DeezerConfig,
    pub discogs: DiscogsConfig,
}

impl Default for CatalogConfig {
    fn default() -> Self {
        Self {
            providers: KNOWN_PROVIDERS.map(str::to_string).into(),
            deezer: DeezerConfig::default(),
            discogs: DiscogsConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeezerConfig {
    pub enabled: bool,
    /// Server to use instead of api.deezer.com.
    pub base_url: Option<String>,
}

impl Default for DeezerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiscogsConfig {
    pub enabled: bool,
    /// Personal access token. Discogs answers nothing without one.
    pub token: Option<Secret>,
    /// Server to use instead of api.discogs.com.
    pub base_url: Option<String>,
}

impl Default for DiscogsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            token: None,
            base_url: None,
        }
    }
}

pub(super) fn default_tree(config: &CatalogConfig) -> Value {
    let providers = config
        .providers
        .iter()
        .map(|name| Value::from(name.as_str()));
    tree([
        ("providers", Value::Array(providers.collect())),
        (
            "deezer",
            tree([("enabled", Value::from(config.deezer.enabled))]),
        ),
        (
            "discogs",
            tree([("enabled", Value::from(config.discogs.enabled))]),
        ),
    ])
}

pub(super) fn apply(config: &mut CatalogConfig, raw: &Value, warnings: &mut Vec<ConfigWarning>) {
    let section = raw.get("catalog");
    let mut fields = Extractor::new(&section, "catalog.", warnings);
    providers(
        &section.get("providers"),
        &mut config.providers,
        &mut fields,
    );
    let deezer = &mut config.deezer;
    fields.set("deezer.enabled", &mut deezer.enabled, boolean);
    fields.set("deezer.base_url", &mut deezer.base_url, base_url);
    let discogs = &mut config.discogs;
    fields.set("discogs.enabled", &mut discogs.enabled, boolean);
    fields.set("discogs.token", &mut discogs.token, secret);
    fields.set("discogs.base_url", &mut discogs.base_url, base_url);
}

/// Unknown names are skipped. The default is kept if no name is known.
fn providers(value: &Value, target: &mut Vec<String>, fields: &mut Extractor<'_>) {
    let entries = match value {
        Value::None => return,
        Value::Array(entries) => entries,
        other => {
            let reason = expected("a list of catalog names", other);
            return fields.invalid("providers", reason);
        }
    };
    let mut names = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        match provider(entry) {
            Ok(name) if names.contains(&name) => {}
            Ok(name) => names.push(name),
            Err(reason) => fields.invalid(&format!("providers[{index}]"), reason),
        }
    }
    if !names.is_empty() || entries.is_empty() {
        *target = names;
    }
}

fn provider(value: &Value) -> Result<String, String> {
    let name = non_empty_text(value)?.trim().to_lowercase();
    if KNOWN_PROVIDERS.contains(&name.as_str()) {
        return Ok(name);
    }
    Err(expected(
        &format!("one of {}", KNOWN_PROVIDERS.join(", ")),
        value,
    ))
}

pub(super) fn base_url(value: &Value) -> Result<Option<String>, String> {
    let url = http_url(value)?;
    Ok(Some(url.trim_end_matches('/').to_string()))
}
