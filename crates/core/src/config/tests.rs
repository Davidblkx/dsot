mod catalogs;

use std::path::{Path, PathBuf};

use super::*;
use crate::error::DsotError;

fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

fn load_text(content: &str) -> ConfigLoadResult {
    let dir = tempfile::tempdir().unwrap();
    let options = ConfigLoadOptions {
        os_config_path: Some(write(dir.path(), "config.toml", content)),
        ..Default::default()
    };
    load(&options).unwrap()
}

fn vars(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn missing_file_yields_defaults_without_warnings() {
    let options = ConfigLoadOptions {
        os_config_path: Some("/definitely/not/here/config.toml".into()),
        ..Default::default()
    };
    let result = load(&options).unwrap();
    assert!(result.warnings.is_empty());
    assert_eq!(result.config.device.name, "dsot-device");
    assert_eq!(result.config.log.level, LogLevel::Info);
    assert_eq!(result.config.network, NetworkConfig::default());
}

#[test]
fn invalid_field_only_resets_that_field() {
    let result = load_text("data_dir = \"/music\"\n[device]\nname = \"nas\"\n[log]\nlevel = 123\n");
    assert!(matches!(
        result.warnings.as_slice(),
        [ConfigWarning::InvalidValue { key, .. }] if key == "log.level"
    ));
    assert_eq!(result.config.log.level, LogLevel::Info);
    assert_eq!(result.config.data_dir, PathBuf::from("/music"));
    assert_eq!(result.config.device.name, "nas");
}

#[test]
fn unknown_log_level_name_is_reported() {
    let result = load_text("[log]\nlevel = \"loud\"\n");
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(
        load_text("[log]\nlevel = \"WARN\"").config.log.level,
        LogLevel::Warn
    );
}

#[test]
fn unknown_keys_warn_and_stay_readable() {
    let result = load_text("[future_section]\nflag = true\n[log]\nlevle = \"debug\"\n");
    let keys: Vec<_> = result.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        keys,
        [
            "unknown key `future_section.flag`",
            "unknown key `log.levle`"
        ]
    );
    assert_eq!(
        result.config.get_raw("future_section.flag"),
        Value::Boolean(true)
    );
    assert_eq!(result.config.get_raw("log.level"), Value::from("info"));
    assert!(result.config.get_raw("nope.nothing").is_none());
}

#[test]
fn scalar_in_place_of_a_section_is_invalid() {
    let result = load_text("log = 5\n");
    assert!(matches!(
        result.warnings.as_slice(),
        [ConfigWarning::InvalidValue { key, .. }] if key == "log"
    ));
}

#[test]
fn invalid_relay_urls_are_skipped_individually() {
    let result = load_text(
        "[network]\nrelay_urls = [\"https://relay.example\", \"ftp://nope\", \"garbage\", 5]\n",
    );
    assert_eq!(result.config.network.relay_urls, ["https://relay.example"]);
    assert_eq!(result.warnings.len(), 3);
}

#[test]
fn layers_apply_in_priority_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut options = ConfigLoadOptions {
        os_config_path: Some(write(
            dir.path(),
            "os.toml",
            "data_dir = \"/os\"\n[device]\nname = \"os\"\n[log]\nlevel = \"warn\"\n",
        )),
        config_path: Some(write(
            dir.path(),
            "explicit.toml",
            "data_dir = \"/explicit\"\n[device]\nname = \"explicit\"\n",
        )),
        ..Default::default()
    };
    let config = load(&options).unwrap().config;
    assert_eq!(config.device.name, "explicit");
    assert_eq!(config.log.level, LogLevel::Warn);

    options.env = vars(&[
        ("DSOT_DEVICE_NAME", "env"),
        ("DSOT_NETWORK_ENABLED", "false"),
        (
            "DSOT_NETWORK_RELAY_URLS",
            "https://a.example, https://b.example",
        ),
        ("DSOT_NETWORK_AUTO_SYNC_ON_START", "false"),
        ("DSOT_NETWORK_AUTO_SYNC_INTERVAL_SECS", "60"),
        ("DSOT_NETWORK_AUTO_SYNC_DEBOUNCE_SECS", "0"),
        ("DSOT_DATA_DIR", "/env"),
        ("UNRELATED", "x"),
    ]);
    options.data_dir = Some("/flag".into());
    let result = load(&options).unwrap();
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    assert_eq!(result.config.device.name, "env");
    assert!(!result.config.network.enabled);
    let network = &result.config.network;
    assert_eq!(network.relay_urls.len(), 2);
    assert!(!network.auto_sync_on_start);
    assert_eq!(network.auto_sync_interval_secs, 60);
    assert_eq!(network.auto_sync_debounce_secs, 0);
    assert_eq!(result.config.data_dir, PathBuf::from("/flag"));
}

#[test]
fn bad_environment_values_are_reported() {
    let options = ConfigLoadOptions {
        env: vars(&[("DSOT_NETWORK_LAZY", "maybe"), ("DSOT_LOG_LEVLE", "debug")]),
        ..Default::default()
    };
    assert_eq!(load(&options).unwrap().warnings.len(), 2);
}

#[test]
fn syntax_errors_and_missing_explicit_files_fail() {
    let dir = tempfile::tempdir().unwrap();
    let options = ConfigLoadOptions {
        config_path: Some(write(dir.path(), "bad.toml", "[log\nlevel=")),
        ..Default::default()
    };
    assert!(matches!(
        load(&options),
        Err(DsotError::ConfigSyntax { .. })
    ));

    let options = ConfigLoadOptions {
        config_path: Some(dir.path().join("missing.toml")),
        ..Default::default()
    };
    assert!(matches!(load(&options), Err(DsotError::ConfigIo { .. })));
}

#[test]
fn template_is_valid_and_not_overwritten_without_force() {
    let result = load_text(DEFAULT_CONFIG_TEMPLATE);
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested/config.toml");
    write_default_config(&path, None, false).unwrap();
    assert!(write_default_config(&path, None, false).is_err());
    let name = "Ana's \"big\" \\ NAS";
    write_default_config(&path, Some(name), true).unwrap();
    let options = ConfigLoadOptions {
        config_path: Some(path),
        ..Default::default()
    };
    assert_eq!(load(&options).unwrap().config.device.name, name);
}

#[test]
fn hostname_falls_back_to_the_system_name() {
    let mut options = ConfigLoadOptions {
        hostname: Some("nas".into()),
        ..Default::default()
    };
    assert_eq!(load(&options).unwrap().config.device.name, "nas");
    options.env = vars(&[("HOSTNAME", "shell-name")]);
    assert_eq!(load(&options).unwrap().config.device.name, "shell-name");
}

#[test]
fn automatic_syncs_are_on_unless_configured_otherwise() {
    let network = NetworkConfig::default();
    assert!(network.auto_sync_on_start);
    assert_eq!(network.auto_sync_interval_secs, 900);
    assert_eq!(network.auto_sync_debounce_secs, 10);
    let dir = tempfile::tempdir().unwrap();
    let text = "[network]\nauto_sync_on_start = false\nauto_sync_interval_secs = -1\n\
                auto_sync_debounce_secs = 3\n";
    let result = load(&ConfigLoadOptions {
        config_path: Some(write(dir.path(), "config.toml", text)),
        ..Default::default()
    });
    let result = result.unwrap();
    let network = &result.config.network;
    assert!(!network.auto_sync_on_start);
    assert_eq!(network.auto_sync_interval_secs, 900);
    assert_eq!(network.auto_sync_debounce_secs, 3);
    assert_eq!(result.warnings.len(), 1);
}

#[test]
fn the_limits_for_queues_can_be_switched_off() {
    let dir = tempfile::tempdir().unwrap();
    let text = "[playback]\nqueue_prune_min_tracks = 0\nqueue_max_saved = \"many\"\n";
    let result = load(&ConfigLoadOptions {
        config_path: Some(write(dir.path(), "config.toml", text)),
        env: vars(&[("DSOT_PLAYBACK_QUEUE_PRUNE_MIN_DURATION_SECS", "60")]),
        ..Default::default()
    });
    let result = result.unwrap();
    let playback = result.config.playback;
    assert_eq!(playback.queue_prune_min_duration_secs, 60);
    assert_eq!(playback.queue_prune_min_tracks, 0);
    assert_eq!(playback.queue_max_saved, 50);
    assert_eq!(result.warnings.len(), 1);
}
