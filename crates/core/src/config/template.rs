//! Commented default `config.toml`.

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::error::{DsotError, Result};

pub const DEFAULT_CONFIG_TEMPLATE: &str = r#"# DSOT device configuration.
# Everything here is local to this device and is never synced.
# Run `dsot config check` after editing to validate this file.
# Every setting can be overridden by an environment variable,
# e.g. DSOT_LOG_LEVEL=debug or DSOT_NETWORK_RELAY_URLS=https://a,https://b

# Where the database, device key and caches live (default: OS data directory).
# data_dir = "/srv/dsot"

[device]
# Name shown to your other devices (default: $HOSTNAME or "dsot-device").
# name = "living-room"

[log]
# trace, debug, info, warn or error
level = "info"
# Write logs to a file instead of stderr.
# file = "/var/log/dsot.log"

[network]
enabled = true
# Start networking only when it is first needed.
lazy = false
# Always-on node without a user interface.
headless = false
# Set to false to never contact relays or public address lookup (LAN only).
relay_enabled = true
# Self-hosted iroh relays; leave empty to use the public ones.
relay_urls = []

[musicbrainz]
# E-mail or URL sent in the User-Agent, as required by MusicBrainz.
# contact = "you@example.com"
"#;

const NAME_PLACEHOLDER: &str = "# name = \"living-room\"";

/// Write the default template to `path`, optionally with a device name.
/// Refuses to replace an existing file unless `force` is set.
pub fn write_default_config(path: &Path, device_name: Option<&str>, force: bool) -> Result<()> {
    let content = match device_name {
        // JSON strings are valid TOML basic strings.
        Some(name) => DEFAULT_CONFIG_TEMPLATE.replace(
            NAME_PLACEHOLDER,
            &format!("name = {}", serde_json::Value::from(name)),
        ),
        None => DEFAULT_CONFIG_TEMPLATE.to_string(),
    };
    let config_io = |source| DsotError::ConfigIo {
        path: path.to_path_buf(),
        source,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(config_io)?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true);
    if force {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    let mut file = options.open(path).map_err(config_io)?;
    file.write_all(content.as_bytes()).map_err(config_io)
}
