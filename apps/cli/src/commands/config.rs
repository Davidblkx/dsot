use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::config::{DsotConfig, write_default_config};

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
    [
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
        (
            "musicbrainz.contact",
            config.musicbrainz.contact.clone().unwrap_or_else(unset),
        ),
    ]
    .map(|(key, value)| format!("{key} = {value}"))
    .join("\n")
}
