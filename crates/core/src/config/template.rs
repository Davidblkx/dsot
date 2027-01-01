//! Commented default `config.toml`.

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::error::{DsotError, Result};

pub const DEFAULT_CONFIG_TEMPLATE: &str = r#"# DSOT device configuration.
# This file is local to this device and is never synced. The settings in
# [musicbrainz], [catalog], [github] and [playback] can also be shared by your
# devices, in the apps or with `dsot config set-shared`. A shared value is used
# instead of the one in this file. `dsot config show` marks those as synced.
# Run `dsot config check` after editing to validate this file.
# Every setting can be overridden by an environment variable,
# e.g. DSOT_LOG_LEVEL=debug or DSOT_NETWORK_RELAY_URLS=https://a,https://b

# Where the database, device key and caches live (default: OS data directory).
# data_dir = "/srv/dsot"

[device]
# Name shown to your other devices (default: the hostname).
# name = "living-room"

[log]
# trace, debug, info, warn or error
level = "info"
# Also write logs to a file.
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
# Read priority of paired devices, see [storage].
# peer_priority = 50
# While DSOT keeps running, it syncs with your other devices after the start,
# regularly (seconds, 0 for never), and once nothing changed on this device for
# a moment (seconds, 0 to not sync after changes).
# auto_sync_on_start = true
# auto_sync_interval_secs = 900
# auto_sync_debounce_secs = 10

[musicbrainz]
# E-mail or URL sent in the User-Agent, as required by MusicBrainz.
# contact = "you@example.com"
# Another server with the same API, such as a mirror.
# base_url = "https://musicbrainz.org"

[catalog]
# Where `dsot file import` looks for albums, in this order, until one matches.
# providers = ["deezer", "musicbrainz", "discogs"]

[catalog.deezer]
# enabled = true

[catalog.discogs]
# enabled = true
# Personal access token from https://www.discogs.com/settings/developers.
# Discogs is skipped without one. Better set DSOT_DISCOGS_TOKEN instead.
# token = ""

[storage]
# Sources of an audio file are tried by ascending priority: by default local
# volumes (10), the cache (20), paired devices (50), then cloud storage (100).
# Size `dsot file cache prune` reduces the download cache to, in bytes.
# cache_max_bytes = 10737418240
# cache_priority = 20
# Storages with `auto_mirror` get a copy of every file in the library
# while DSOT keeps running. How many files at the same time (1 to 8), and how
# many bytes per second all of them together may use (0 for no limit).
# mirror_max_concurrent = 1
# mirror_max_bytes_per_sec = 0

# The "default" volume is a `dsot` folder in your music directory.
# Add other folders, drives or players under a name of your choice:
# [storage.local.example]
# path = "/mnt/music"
# priority = 10
# "read_only" (default) never changes your files; "managed" lets DSOT add and
# remove files there.
# mode = "read_only"
# Where files are placed in a managed volume.
# layout = "{artist}/{album}/{disc}-{track:02} - {title}.{ext}"
# Set to false for volumes that are often away, like a music player.
# advertise_to_peers = true
# Set to true to never write tags into the files of a managed volume.
# no_metadata = false
# Set to true to copy every file of the library to this managed volume.
# auto_mirror = false

# S3-compatible storage (AWS S3, Backblaze B2, Cloudflare R2, MinIO…):
# [storage.s3.cloud]
# bucket = "my-music"
# region = "us-east-1"
# endpoint = "https://s3.example.com"
# prefix = "audio/"
# priority = 100
# mode = "managed"
# path_style = false
# Writing tags changes a file, so files with a copy here are left alone.
# no_metadata = true
# Set to true to upload every file of the library.
# auto_mirror = false
# Credentials can also be set with DSOT_S3_CLOUD_ACCESS_KEY_ID and
# DSOT_S3_CLOUD_SECRET_ACCESS_KEY.
# access_key_id = ""
# secret_access_key = ""

[http]
# REST API and web interface of `dsot serve`; also started by `--http`.
# enabled = false
# Use 0.0.0.0:8080 to accept connections from other machines.
# bind = "127.0.0.1:8080"
# Ask for the password or an API token. Can only be turned off for connections
# from this machine.
# auth_required = true
# Set to true behind a reverse proxy with HTTPS.
# secure_cookies = false
# Where `dsot web install` puts the web interface (default: in data_dir).
# web_dir = "/srv/dsot-web"
# Download it from here instead of from the releases of DSOT.
# web_release_url = "https://example.com/dsot-web.zip"

[github]
# "Report an issue" in the apps creates an issue in this repository. It needs a
# fine-grained personal access token for it, with "Issues: Read and write".
# Better set DSOT_GITHUB_TOKEN instead.
# token = ""
# repo = "Davidblkx/dsot"
# Labels of every issue.
# default_labels = ["from-app"]
# Another server with the same API, such as GitHub Enterprise.
# base_url = "https://api.github.com"

[playback]
# Every queue is kept, so that you can go on with it later, here or on another
# device. Starting a new one deletes those that no device is using, if they are
# shorter than this many seconds and also do not have more tracks than this.
# Set one of them to 0 to keep short queues.
# queue_prune_min_duration_secs = 1800
# queue_prune_min_tracks = 4
# The oldest ones are deleted if there are more than this; 0 for no limit.
# queue_max_saved = 50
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
