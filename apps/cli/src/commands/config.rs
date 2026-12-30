use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::config::{
    CatalogConfig, DsotConfig, GitHubConfig, LocalVolumeConfig, S3BackendConfig, Secret,
    StorageConfig, write_default_config,
};

use crate::context::{ConfigSources, Output};

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Write a commented default configuration file.
    Init {
        /// Replace an existing file.
        #[arg(long)]
        force: bool,
    },
    /// Print the resolved configuration.
    Show,
    /// Validate the configuration strictly, failing on any problem.
    Check,
}

pub fn run(command: ConfigCommand, sources: &ConfigSources, output: Output) -> Result<()> {
    match command {
        ConfigCommand::Init { force } => init(sources, force, output),
        ConfigCommand::Show => show(sources, output),
        ConfigCommand::Check => check(sources, output),
    }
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
    let result = sources.load()?;
    for warning in &result.warnings {
        eprintln!("warning: {warning}");
    }
    output.emit(&result.config, || describe(&result.config))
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

fn describe(config: &DsotConfig) -> String {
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
    lines.join("\n")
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
