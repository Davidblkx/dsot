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
        ("DSOT_DATA_DIR", "/env"),
        ("UNRELATED", "x"),
    ]);
    options.data_dir = Some("/flag".into());
    let result = load(&options).unwrap();
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    assert_eq!(result.config.device.name, "env");
    assert!(!result.config.network.enabled);
    assert_eq!(result.config.network.relay_urls.len(), 2);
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
fn musicbrainz_servers_must_be_http_urls() {
    let result = load_text("[musicbrainz]\nbase_url = \"https://mb.example\"\n");
    assert_eq!(result.warnings, []);
    let url = result.config.musicbrainz.base_url;
    assert_eq!(url.as_deref(), Some("https://mb.example"));

    let result = load_text("[musicbrainz]\nbase_url = \"mb.example\"\n");
    assert_eq!(result.config.musicbrainz.base_url, None);
    assert!(matches!(
        result.warnings.as_slice(),
        [ConfigWarning::InvalidValue { key, .. }] if key == "musicbrainz.base_url"
    ));

    let options = ConfigLoadOptions {
        env: vars(&[("DSOT_MUSICBRAINZ_BASE_URL", "http://127.0.0.1:5000")]),
        ..Default::default()
    };
    let url = load(&options).unwrap().config.musicbrainz.base_url;
    assert_eq!(url.as_deref(), Some("http://127.0.0.1:5000"));
}

#[test]
fn catalogs_have_a_default_order() {
    let result = load(&ConfigLoadOptions::default()).unwrap();
    let catalog = &result.config.catalog;
    assert_eq!(catalog.providers, ["deezer", "musicbrainz", "discogs"]);
    assert!(catalog.deezer.enabled && catalog.discogs.enabled);
    assert_eq!(catalog.discogs.token, None);
    assert_eq!(result.config.get_raw("catalog.deezer.enabled"), true.into());
}

#[test]
fn catalog_settings_fail_one_by_one() {
    let result = load_text(
        "[catalog]\nproviders = [\"Deezer\", \"bogus\", \"deezer\"]\n\
         [catalog.deezer]\nenabled = \"maybe\"\nbase_url = \"https://dz.example/\"\n\
         [catalog.discogs]\nenabled = false\nbase_url = \"nowhere\"\ntoken = 424242\ntokn = 1\n",
    );
    let catalog = &result.config.catalog;
    assert_eq!(catalog.providers, ["deezer"]);
    assert!(catalog.deezer.enabled && !catalog.discogs.enabled);
    let url = catalog.deezer.base_url.as_deref();
    assert_eq!(url, Some("https://dz.example"));
    assert_eq!(
        (&catalog.discogs.base_url, &catalog.discogs.token),
        (&None, &None)
    );
    let mut keys: Vec<_> = result
        .warnings
        .iter()
        .map(|warning| match warning {
            ConfigWarning::InvalidValue { key, .. } | ConfigWarning::UnknownKey { key } => {
                key.as_str()
            }
        })
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "catalog.deezer.enabled",
            "catalog.discogs.base_url",
            "catalog.discogs.token",
            "catalog.discogs.tokn",
            "catalog.providers[1]",
        ]
    );
    assert!(!format!("{:?}", result.warnings).contains("424242"));

    let result = load_text("[catalog]\nproviders = [\"bogus\"]\n");
    assert_eq!(result.config.catalog.providers.len(), 3, "the default");
    let result = load_text("[catalog]\nproviders = []\n");
    assert!(result.config.catalog.providers.is_empty() && result.warnings.is_empty());
}

#[test]
fn catalogs_are_configured_by_the_environment() {
    let options = ConfigLoadOptions {
        env: vars(&[
            ("DSOT_CATALOG_PROVIDERS", "discogs, musicbrainz"),
            ("DSOT_DEEZER_ENABLED", "false"),
            ("DSOT_DEEZER_BASE_URL", "http://127.0.0.1:1/"),
            ("DSOT_DISCOGS_ENABLED", "true"),
            ("DSOT_DISCOGS_TOKEN", "secret123"),
            ("DSOT_DISCOGS_BASE_URL", "http://127.0.0.1:2"),
        ]),
        ..Default::default()
    };
    let result = load(&options).unwrap();
    assert_eq!(result.warnings, []);
    let catalog = &result.config.catalog;
    assert_eq!(catalog.providers, ["discogs", "musicbrainz"]);
    assert!(!catalog.deezer.enabled);
    let url = catalog.deezer.base_url.as_deref();
    assert_eq!(url, Some("http://127.0.0.1:1"));
    let token = catalog.discogs.token.as_ref();
    assert_eq!(token.unwrap().expose(), "secret123");
    let json = serde_json::to_string(&result.config).unwrap();
    let printed = format!("{:?} {json}", result.config);
    assert!(!printed.contains("secret123") && json.contains("***"));
}
