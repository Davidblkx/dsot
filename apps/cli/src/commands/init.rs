use anyhow::{Result, bail};
use clap::Args;
use dsot_core::config::write_default_config;
use dsot_core::files::LocalStorage;
use dsot_core::storage::SharedStore;
use serde_json::json;

use crate::context::{ConfigSources, Context};

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Name for this device. Creates the config file, which must not exist yet.
    #[arg(long)]
    name: Option<String>,
}

/// Safe to repeat: existing keys and data are kept.
pub fn run(args: InitArgs, sources: &ConfigSources, context: &Context) -> Result<()> {
    if let Some(name) = &args.name {
        save_name(name, sources, context)?;
    }
    let (identity, store) = context.open_device()?;
    let store = SharedStore::new(store);
    LocalStorage::new(store.clone(), identity.endpoint_id(), &context.config)
        .prepare_default_volume()?;
    let library_id = store.with(|store| Ok(store.library_id()))?;
    let name = args.name.as_ref().unwrap_or(&context.config.device.name);
    let device_id = identity.endpoint_id().to_string();
    let data_dir = context.config.data_dir.display().to_string();
    let report = json!({
        "library_id": library_id,
        "device_id": device_id,
        "device_name": name,
        "data_dir": data_dir,
    });
    context.output.emit(&report, || {
        super::fields(&[
            ("Library", Some(library_id.to_string())),
            ("Device", Some(device_id.clone())),
            ("Name", Some(name.clone())),
            ("Data", Some(data_dir.clone())),
        ])
    })
}

fn save_name(name: &str, sources: &ConfigSources, context: &Context) -> Result<()> {
    if *name == context.config.device.name {
        return Ok(());
    }
    let path = sources.target_path()?;
    if path.exists() {
        // Rewriting the file would lose comments made by hand.
        bail!(
            "{} already exists; set `name` under `[device]` there instead",
            path.display()
        );
    }
    write_default_config(&path, Some(name), false)?;
    Ok(())
}
