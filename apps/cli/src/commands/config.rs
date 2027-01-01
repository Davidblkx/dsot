use std::io::Read;

use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::config::{
    CatalogConfig, ConfigLoadResult, DsotConfig, GitHubConfig, LocalVolumeConfig, PlaybackConfig,
    S3BackendConfig, SYNCED_KEYS, Secret, StorageConfig, not_shared, parse_synced_setting,
    write_default_config,
};
use serde_json::json;

use crate::context::{ConfigSources, Context, Output};

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Write a commented default configuration file.
    Init {
        /// Replace an existing file.
        #[arg(long)]
        force: bool,
    },
    /// Print the resolved configuration, including what your devices share.
    Show,
    /// Validate the configuration file strictly, failing on any problem.
    Check,
    /// Change a setting for all your devices. They get it with the next sync.
    SetShared {
        /// Such as `playback.queue_max_saved`.
        key: String,
        /// Lists are separated by commas, and nothing unsets it. Read from
        /// standard input if omitted, which is better for tokens.
        value: Option<String>,
    },
    /// Stop sharing a setting: every device uses its own configuration again.
    UnsetShared { key: String },
}

pub fn run(command: ConfigCommand, sources: &ConfigSources, output: Output) -> Result<()> {
    match command {
        ConfigCommand::Init { force } => init(sources, force, output),
        ConfigCommand::Show => show(sources, output),
        ConfigCommand::Check => check(sources, output),
        ConfigCommand::SetShared { key, value } => set_shared(&key, value, sources, output),
        ConfigCommand::UnsetShared { key } => unset_shared(&key, sources, output),
    }
}

fn set_shared(
    key: &str,
    value: Option<String>,
    sources: &ConfigSources,
    output: Output,
) -> Result<()> {
    let value = match value {
        Some(value) => value,
        None => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            text.trim_end_matches(['\r', '\n']).to_string()
        }
    };
    let setting = parse_synced_setting(key, &value)?;
    let mut store = Context::load(sources, output)?.open_store()?;
    store.library().put_settings(&setting)?;
    // Without the value, which can be a token.
    output.emit(&json!({ "key": key, "shared": true }), || {
        format!("{key} is now the same on all your devices")
    })
}

fn unset_shared(key: &str, sources: &ConfigSources, output: Output) -> Result<()> {
    if !SYNCED_KEYS.contains(&key) {
        return Err(not_shared(key).into());
    }
    let mut store = Context::load(sources, output)?.open_store()?;
    let was_shared = store.library().remove_setting(key)?;
    let report = json!({ "key": key, "shared": false, "was_shared": was_shared });
    output.emit(&report, || {
        if was_shared {
            format!("{key} is now up to every device")
        } else {
            format!("{key} was not shared")
        }
    })
}

fn init(sources: &ConfigSources, force: bool, output: Output) -> Result<()> {
    let path = sources.target_path()?;
    if path.exists() && !force {
        bail!(
            "{} already exists; use --force to replace it",
            path.display()
        );
    }
    write_default_config(&path, None, force)?;
    output.emit(&serde_json::json!({ "path": path }), || {
        format!("wrote {}", path.display())
    })
}

fn show(sources: &ConfigSources, output: Output) -> Result<()> {
    let result = sources.load_with_synced()?;
    for warning in &result.warnings {
        eprintln!("warning: {warning}");
    }
    let mut report = serde_json::to_value(&result.config)?;
    report["synced_keys"] = json!(result.synced_keys);
    report["env_overridden_keys"] = json!(result.env_overridden_keys);
    output.emit(&report, || {
        let lines = describe(&result.config);
        let lines = lines.into_iter().map(|line| mark(line, &result));
        lines.collect::<Vec<_>>().join("\n")
    })
}

/// Say where the value of a shared setting comes from.
fn mark(line: String, result: &ConfigLoadResult) -> String {
    let has = |keys: &[String]| {
        let key = line.split_once(" = ").map(|(key, _)| key);
        keys.iter().any(|other| Some(other.as_str()) == key)
    };
    if has(&result.env_overridden_keys) {
        return format!("{line} (environment)");
    }
    if has(&result.synced_keys) {
        return format!("{line} (synced)");
    }
    line
}

fn check(sources: &ConfigSources, output: Output) -> Result<()> {
    let result = sources.load()?;
    for warning in &result.warnings {
        eprintln!("error: {warning}");
    }
    if !result.warnings.is_empty() {
        bail!("configuration has {} problem(s)", result.warnings.len());
    }
    output.emit(&serde_json::json!({ "valid": true }), || {
        "configuration is valid".to_string()
    })
}

fn describe(config: &DsotConfig) -> Vec<String> {
    let unset = || "(not set)".to_string();
    let network = &config.network;
    let log_file = config.log.file.as_ref();
    let mut lines: Vec<_> = [
        ("data_dir", config.data_dir.display().to_string()),
        ("device.name", config.device.name.clone()),
        ("log.level", config.log.level.to_string()),
        (
            "log.file",
            log_file.map_or_else(unset, |path| path.display().to_string()),
        ),
        ("network.enabled", network.enabled.to_string()),
        ("network.lazy", network.lazy.to_string()),
        ("network.headless", network.headless.to_string()),
        ("network.relay_enabled", network.relay_enabled.to_string()),
        (
            "network.relay_urls",
            format!("[{}]", network.relay_urls.join(", ")),
        ),
        ("network.peer_priority", network.peer_priority.to_string()),
        (
            "musicbrainz.contact",
            config.musicbrainz.contact.clone().unwrap_or_else(unset),
        ),
        (
            "musicbrainz.base_url",
            config.musicbrainz.base_url.clone().unwrap_or_else(unset),
        ),
    ]
    .map(|(key, value)| format!("{key} = {value}"))
    .into();
    lines.extend(describe_catalog(&config.catalog));
    lines.extend(describe_storage(&config.storage));
    lines.extend(describe_github(&config.github));
    lines.extend(describe_playback(&config.playback));
    lines
}

fn describe_playback(playback: &PlaybackConfig) -> [String; 3] {
    let duration = playback.queue_prune_min_duration_secs;
    [
        ("queue_prune_min_duration_secs", duration.to_string()),
        (
            "queue_prune_min_tracks",
            playback.queue_prune_min_tracks.to_string(),
        ),
        ("queue_max_saved", playback.queue_max_saved.to_string()),
    ]
    .map(|(key, value)| format!("playback.{key} = {value}"))
}

fn describe_catalog(catalog: &CatalogConfig) -> Vec<String> {
    let (deezer, discogs) = (&catalog.deezer, &catalog.discogs);
    [
        ("providers", format!("[{}]", catalog.providers.join(", "))),
        ("deezer.enabled", deezer.enabled.to_string()),
        ("deezer.base_url", optional(&deezer.base_url)),
        ("discogs.enabled", discogs.enabled.to_string()),
        ("discogs.token", secret(&discogs.token)),
        ("discogs.base_url", optional(&discogs.base_url)),
    ]
    .map(|(key, value)| format!("catalog.{key} = {value}"))
    .into()
}

fn describe_github(github: &GitHubConfig) -> Vec<String> {
    [
        ("token", secret(&github.token)),
        ("repo", github.repo.clone()),
        (
            "default_labels",
            format!("[{}]", github.default_labels.join(", ")),
        ),
        ("base_url", optional(&github.base_url)),
    ]
    .map(|(key, value)| format!("github.{key} = {value}"))
    .into()
}

fn describe_storage(storage: &StorageConfig) -> Vec<String> {
    let mut lines = vec![
        format!("storage.cache_max_bytes = {}", storage.cache_max_bytes),
        format!("storage.cache_priority = {}", storage.cache_priority),
    ];
    let mut section = |kind: &str, name: &str, fields: Vec<(&str, String)>| {
        let line = |(key, value)| format!("storage.{kind}.{name}.{key} = {value}");
        lines.extend(fields.into_iter().map(line));
    };
    for (name, volume) in &storage.local {
        section("local", name, volume_fields(volume));
    }
    for (name, backend) in &storage.s3 {
        section("s3", name, s3_fields(backend));
    }
    lines
}

fn volume_fields(volume: &LocalVolumeConfig) -> Vec<(&'static str, String)> {
    vec![
        ("path", volume.path.display().to_string()),
        ("priority", volume.priority.to_string()),
        ("mode", volume.mode.to_string()),
        ("layout", volume.layout.clone()),
        ("advertise_to_peers", volume.advertise_to_peers.to_string()),
        ("no_metadata", volume.no_metadata.to_string()),
    ]
}

fn optional(value: &Option<String>) -> String {
    value.clone().unwrap_or_else(|| "(not set)".to_string())
}

/// `Debug` hides the values of credentials.
fn secret(value: &Option<Secret>) -> String {
    value
        .as_ref()
        .map_or_else(|| "(not set)".to_string(), |secret| format!("{secret:?}"))
}

fn s3_fields(backend: &S3BackendConfig) -> Vec<(&'static str, String)> {
    vec![
        ("endpoint", optional(&backend.endpoint)),
        ("region", backend.region.clone()),
        ("bucket", backend.bucket.clone()),
        ("prefix", optional(&backend.prefix)),
        ("priority", backend.priority.to_string()),
        ("mode", backend.mode.to_string()),
        ("path_style", backend.path_style.to_string()),
        ("no_metadata", backend.no_metadata.to_string()),
        ("access_key_id", secret(&backend.access_key_id)),
        ("secret_access_key", secret(&backend.secret_access_key)),
    ]
}
