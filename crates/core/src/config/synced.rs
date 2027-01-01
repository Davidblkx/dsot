//! Settings that all devices share, and how they fit into the configuration:
//! environment → shared → `config.toml` → defaults.

use std::collections::BTreeMap;

use bakunin_config::Value;
use serde::Serialize;
use serde_json::Value as Json;

use super::edit::ConfigPatch;
use super::extract::{self, FieldKind};
use super::{
    CatalogConfig, ConfigLoadResult, ConfigWarning, DsotConfig, GitHubConfig, MusicBrainzConfig,
    PlaybackConfig, RawTree, Secret, env,
};
use crate::error::{DsotError, Result};
use crate::model::SyncedSettings;

/// Keys that are shared. Everything else stays on its device.
pub const SYNCED_KEYS: [&str; 13] = [
    "playback.queue_prune_min_duration_secs",
    "playback.queue_prune_min_tracks",
    "playback.queue_max_saved",
    "catalog.providers",
    "catalog.deezer.enabled",
    "catalog.discogs.enabled",
    "catalog.discogs.token",
    "musicbrainz.contact",
    "musicbrainz.base_url",
    "github.token",
    "github.repo",
    "github.default_labels",
    "github.base_url",
];

/// Sections with shared settings.
const SECTIONS: [&str; 4] = ["playback.", "catalog.", "musicbrainz.", "github."];

impl ConfigLoadResult {
    /// Put the shared settings on top of this configuration, except where the
    /// environment has its own value. Values that are not valid are skipped.
    #[must_use]
    pub fn with_synced(&self, settings: &SyncedSettings) -> Self {
        let mut result = self.clone();
        let mut problems = Vec::new();
        let shared = SYNCED_KEYS
            .iter()
            .filter_map(|key| settings.0.get_key_value(*key));
        let mut raw = self.config.raw.0.clone();
        for (key, value) in shared {
            result.synced_keys.push(key.clone());
            if self.env_overridden_keys.contains(key) {
                continue;
            }
            let value = value.as_ref().map(from_json);
            let found = value.as_ref().map(|value| check(key, value));
            // Single entries of a list are skipped by themselves.
            let problem = found.and_then(|found| found.into_iter().find(|p| concerns(p, key)));
            match problem {
                Some(problem) => problems.push(problem),
                None => replace(&mut raw, key, value),
            }
        }
        // These sections are checked again.
        result.warnings.retain(|warning| match warning {
            ConfigWarning::InvalidValue { key, .. } => {
                !SECTIONS.iter().any(|section| key.starts_with(section))
            }
            ConfigWarning::UnknownKey { .. } => true,
        });
        reset(&mut result.config);
        extract::apply_shared(&mut result.config, &raw, &mut result.warnings);
        result.config.raw = RawTree(raw);
        problems.retain(|problem| !result.warnings.iter().any(|w| w.key() == problem.key()));
        result.warnings.extend(problems);
        result
    }
}

fn concerns(problem: &ConfigWarning, key: &str) -> bool {
    problem.key() == key
}

fn reset(config: &mut DsotConfig) {
    config.musicbrainz = MusicBrainzConfig::default();
    config.catalog = CatalogConfig::default();
    config.github = GitHubConfig::default();
    config.playback = PlaybackConfig::default();
}

/// Problems of a value on its own.
fn check(key: &str, value: &Value) -> Vec<ConfigWarning> {
    let mut raw = Value::new_map();
    replace(&mut raw, key, Some(value.clone()));
    let mut config = super::loader::defaults(&super::ConfigLoadOptions::default());
    let mut problems = Vec::new();
    extract::apply_shared(&mut config, &raw, &mut problems);
    problems
}

/// Set or remove the value at a dotted path.
fn replace(tree: &mut Value, path: &str, value: Option<Value>) {
    if !tree.is_map() {
        *tree = Value::new_map();
    }
    let Value::Map(map) = tree else { return };
    match (path.split_once('.'), value) {
        (Some((key, rest)), value) => {
            replace(map.entry(key.to_string()).or_default(), rest, value);
        }
        (None, Some(value)) => {
            map.insert(path.to_string(), value);
        }
        (None, None) => {
            map.remove(path);
        }
    }
}

fn from_json(json: &Json) -> Value {
    match json {
        Json::Null => Value::None,
        Json::Bool(flag) => Value::from(*flag),
        Json::String(text) => Value::from(text.as_str()),
        Json::Array(entries) => Value::Array(entries.iter().map(from_json).collect()),
        Json::Object(_) => Value::new_map(), // no setting is one
        Json::Number(number) => match (number.as_i64(), number.as_u64()) {
            (Some(number), _) => Value::Integer(number),
            (None, Some(number)) => Value::UInteger(number),
            (None, None) => Value::Float(number.as_f64().unwrap_or(f64::NAN)),
        },
    }
}

/// Read a value like one of an environment variable. Empty text unsets it.
pub fn parse_synced_setting(key: &str, text: &str) -> Result<SyncedSettings> {
    let fields = extract::FIELDS.iter().find(|(path, _)| *path == key);
    let (Some((_, kind)), true) = (fields, SYNCED_KEYS.contains(&key)) else {
        return Err(not_shared(key));
    };
    let value = match env::parse(text, *kind) {
        Value::Boolean(flag) => flag.into(),
        Value::Integer(number) => number.into(),
        Value::Array(_) => env::list(text).into(),
        _ => Json::from(text),
    };
    let is_unset = *kind != FieldKind::List && text.trim().is_empty();
    let mut changes = Changes::default();
    changes
        .0
        .insert(key.to_string(), (!is_unset).then_some(value));
    changes.checked()
}

pub fn not_shared(key: &str) -> DsotError {
    DsotError::InvalidInput(format!(
        "`{key}` is not a shared setting; those are {}",
        SYNCED_KEYS.join(", ")
    ))
}

#[derive(Default)]
struct Changes(BTreeMap<String, Option<Json>>);

impl Changes {
    fn set<T: Serialize>(&mut self, key: &str, value: Option<T>) {
        // `null` stands for a setting without a value.
        if let Some(Ok(value)) = value.map(serde_json::to_value) {
            self.0
                .insert(key.to_string(), (!value.is_null()).then_some(value));
        }
    }

    /// Ignores what stands for a hidden secret. Empty text unsets it.
    fn set_secret(&mut self, key: &str, value: Option<Option<Secret>>) {
        match value {
            Some(Some(secret)) if secret.is_placeholder() => {}
            value => {
                let text = |secret: Option<Secret>| {
                    let text = secret.map(|secret| secret.expose().to_string());
                    text.filter(|text| !text.trim().is_empty())
                };
                self.set(key, value.map(text));
            }
        }
    }

    /// Fails at the first value that is not valid.
    fn checked(self) -> Result<SyncedSettings> {
        for (key, value) in &self.0 {
            let problems = value.as_ref().map(|value| check(key, &from_json(value)));
            if let Some(problem) = problems.unwrap_or_default().first() {
                return Err(DsotError::ConfigRejected(problem.to_string()));
            }
        }
        Ok(SyncedSettings(self.0))
    }
}

impl ConfigPatch {
    /// Move the shared settings out of this patch. The rest is for
    /// `config.toml`. Fails if a value is not valid.
    pub(crate) fn take_synced(&mut self) -> Result<SyncedSettings> {
        let mut changes = Changes::default();
        if let Some(playback) = self.playback.take() {
            let duration = playback.queue_prune_min_duration_secs;
            changes.set("playback.queue_prune_min_duration_secs", duration);
            let tracks = playback.queue_prune_min_tracks;
            changes.set("playback.queue_prune_min_tracks", tracks);
            changes.set("playback.queue_max_saved", playback.queue_max_saved);
        }
        if let Some(musicbrainz) = self.musicbrainz.take() {
            changes.set("musicbrainz.contact", musicbrainz.contact);
            changes.set("musicbrainz.base_url", musicbrainz.base_url);
        }
        if let Some(github) = self.github.take() {
            changes.set_secret("github.token", github.token);
            changes.set("github.repo", github.repo);
            changes.set("github.default_labels", github.default_labels);
            changes.set("github.base_url", github.base_url);
        }
        self.take_catalogs(&mut changes);
        changes.checked()
    }

    /// The servers of Deezer and Discogs are not shared.
    fn take_catalogs(&mut self, changes: &mut Changes) {
        let Some(catalog) = &mut self.catalog else {
            return;
        };
        changes.set("catalog.providers", catalog.providers.take());
        if let Some(deezer) = &mut catalog.deezer {
            changes.set("catalog.deezer.enabled", deezer.enabled.take());
        }
        if let Some(discogs) = &mut catalog.discogs {
            changes.set("catalog.discogs.enabled", discogs.enabled.take());
            changes.set_secret("catalog.discogs.token", discogs.token.take());
        }
        catalog
            .deezer
            .take_if(|deezer| *deezer == Default::default());
        catalog
            .discogs
            .take_if(|discogs| *discogs == Default::default());
        self.catalog
            .take_if(|catalog| *catalog == Default::default());
    }
}

#[cfg(test)]
#[path = "synced_tests.rs"]
mod tests;
