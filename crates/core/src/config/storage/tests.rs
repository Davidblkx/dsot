use std::path::{Path, PathBuf};

use super::*;
use crate::config::{ConfigLoadOptions, ConfigLoadResult, ConfigWarning, load};

fn load_with(content: &str, env: &[(&str, &str)]) -> ConfigLoadResult {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, content).unwrap();
    let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    load(&ConfigLoadOptions {
        config_path: Some(path),
        data_dir: Some("/data".into()),
        env: env.collect(),
        ..Default::default()
    })
    .unwrap()
}

fn keys(result: &ConfigLoadResult) -> Vec<&str> {
    let key = |warning| match warning {
        &ConfigWarning::InvalidValue { ref key, .. } | &ConfigWarning::UnknownKey { ref key } => {
            key.as_str()
        }
    };
    result.warnings.iter().map(key).collect()
}

#[test]
fn defaults_include_a_managed_volume() {
    let result = load_with("", &[]);
    assert!(result.warnings.is_empty());
    let storage = &result.config.storage;
    assert_eq!(storage.cache_max_bytes, 10 * 1024 * 1024 * 1024);
    assert_eq!(storage.cache_priority, 20);
    assert_eq!(result.config.network.peer_priority, 50);
    assert_eq!(storage.local.len(), 1);
    let volume = &storage.local[DEFAULT_VOLUME];
    assert_eq!(volume.path, default_volume_path(Path::new("/data")));
    assert_eq!((volume.priority, volume.mode), (10, StorageMode::Managed));
    assert!(volume.advertise_to_peers);
    assert_eq!(
        result.config.get_raw("storage.cache_priority").to_string(),
        "20"
    );
}

#[test]
fn volumes_are_read_only_unless_opted_in() {
    let result = load_with(
        "[storage.local.archive]\npath = \"/archive\"\n\
         [storage.local.default]\npriority = 5\n\
         [storage.local.player]\npath = \"/player\"\nmode = \"managed\"\n\
         advertise_to_peers = false\nlayout = \"{title}.{ext}\"\n",
        &[],
    );
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    let local = &result.config.storage.local;
    let archive = LocalVolumeConfig::new("/archive", StorageMode::ReadOnly);
    assert_eq!(local["archive"], archive);
    assert_eq!(local["default"].priority, 5);
    assert_eq!(local["default"].mode, StorageMode::Managed);
    assert_eq!(
        local["default"].path,
        default_volume_path(Path::new("/data"))
    );
    assert_eq!(local["player"].mode, StorageMode::Managed);
    assert_eq!(local["player"].layout, "{title}.{ext}");
    assert!(!local["player"].advertise_to_peers);
}

#[test]
fn problems_only_affect_the_entry_or_field_they_are_in() {
    let result = load_with(
        "[storage]\ncache_max_bytes = -1\ncache_priority = 7\ntypo = 1\n\
         [storage.local]\nscalar = 5\n\
         [storage.local._cache]\npath = \"/x\"\n\
         [storage.local.bad-path]\npath = 5\n\
         [storage.local.good]\npath = \"/good\"\npriority = 70000\nmode = \"rw\"\n\
         layout = \"{nope}\"\ncolor = \"red\"\n\
         [storage.local.no-path]\npriority = 1\n\
         [storage.local.relative]\npath = \"music\"\n\
         [storage.s3.broken]\nregion = \"x\"\n\
         [storage.s3.ftp]\nbucket = \"b\"\nendpoint = \"ftp://x\"\n\
         [storage.s3.good]\nbucket = \"b\"\n\
         [storage.s3.ok]\nbucket = \"b\"\nprefix = \"\"\n",
        &[],
    );
    let storage = &result.config.storage;
    assert_eq!(storage.cache_max_bytes, 10 * 1024 * 1024 * 1024);
    assert_eq!(storage.cache_priority, 7);
    let names: Vec<_> = storage.local.keys().collect();
    assert_eq!(names, ["default", "good"]);
    let good = LocalVolumeConfig::new("/good", StorageMode::ReadOnly);
    assert_eq!(storage.local["good"], good);
    assert_eq!(storage.s3.keys().collect::<Vec<_>>(), ["ok"]);

    let mut found = keys(&result);
    found.sort_unstable();
    assert_eq!(
        found,
        [
            "storage.cache_max_bytes",
            "storage.local._cache",
            "storage.local.bad-path.path",
            "storage.local.good.color",
            "storage.local.good.layout",
            "storage.local.good.mode",
            "storage.local.good.priority",
            "storage.local.no-path.path",
            "storage.local.relative.path",
            "storage.local.scalar",
            "storage.s3.broken.bucket",
            "storage.s3.ftp.endpoint",
            "storage.s3.good",
            "storage.typo",
        ]
    );
}

#[test]
fn environment_overrides_credentials_and_settings() {
    let result = load_with(
        "[storage.s3.b2-archive]\nbucket = \"b\"\naccess_key_id = \"file-id\"\n\
         secret_access_key = \"file-secret\"\n",
        &[
            ("DSOT_S3_B2_ARCHIVE_ACCESS_KEY_ID", "env-id"),
            ("DSOT_S3_B2_ARCHIVE_SECRET_ACCESS_KEY", "env-secret"),
            ("DSOT_S3_OTHER_SECRET_ACCESS_KEY", "lost"),
            ("DSOT_STORAGE_CACHE_MAX_BYTES", "1000"),
            ("DSOT_STORAGE_CACHE_PRIORITY", "many"),
            ("DSOT_NETWORK_PEER_PRIORITY", "9"),
        ],
    );
    assert_eq!(
        keys(&result),
        ["storage.cache_priority", "DSOT_S3_OTHER_SECRET_ACCESS_KEY"]
    );
    let config = &result.config;
    let backend = &config.storage.s3["b2-archive"];
    assert_eq!(backend.access_key_id, Some(Secret::new("env-id")));
    assert_eq!(backend.secret_access_key, Some(Secret::new("env-secret")));
    assert_eq!(config.storage.cache_max_bytes, 1000);
    assert_eq!(config.network.peer_priority, 9);
}

#[test]
fn secrets_are_never_printed() {
    let result = load_with(
        "[storage.s3.a]\nbucket = \"b\"\nsecret_access_key = \"hunter2\"\n\
         [storage.s3.b]\nbucket = \"b\"\nsecret_access_key = 424242\n",
        &[("DSOT_S3_A_ACCESS_KEY_ID", "hunter3")],
    );
    let printed = format!(
        "{:?} {:?} {}",
        result.config,
        result.warnings,
        serde_json::to_string(&result.config).unwrap()
    );
    for secret in ["hunter", "424242"] {
        assert!(!printed.contains(secret), "{printed}");
    }
    assert_eq!(result.warnings.len(), 1);
}

#[test]
fn template_examples_are_valid() {
    let (_, section) = crate::config::DEFAULT_CONFIG_TEMPLATE
        .split_once("\n[storage]\n")
        .unwrap();
    let is_example = |line: &str| line.starts_with('[') || line.contains(" = ");
    let examples: Vec<_> = section
        .lines()
        .map(|line| line.strip_prefix("# ").unwrap_or(line))
        .filter(|line| is_example(line))
        .collect();
    let result = load_with(&format!("[storage]\n{}", examples.join("\n")), &[]);
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    assert!(result.config.storage.local.contains_key("example"));
    assert!(result.config.storage.s3.contains_key("cloud"));
}

#[test]
fn volume_paths_may_have_any_name() {
    let result = load_with(
        "[storage.local.\"my.disk\"]\npath = \"/mnt/my disk\"\n",
        &[],
    );
    assert!(result.warnings.is_empty());
    let volume = &result.config.storage.local["my.disk"];
    assert_eq!(volume.path, PathBuf::from("/mnt/my disk"));
}

#[test]
fn tags_are_only_written_where_it_is_safe() {
    let result = load_with(
        "[storage.local.archive]\npath = \"/a\"\nno_metadata = false\n\
         [storage.local.player]\npath = \"/p\"\nmode = \"managed\"\n\
         [storage.local.master]\npath = \"/m\"\nmode = \"managed\"\nno_metadata = true\n\
         [storage.s3.cloud]\nbucket = \"b\"\n\
         [storage.s3.scratch]\nbucket = \"b\"\nno_metadata = false\n",
        &[],
    );
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    let storage = &result.config.storage;
    let local = |name: &str| storage.local[name].no_metadata;
    assert!(local("archive") && local("master"));
    assert!(!local("player") && !local(DEFAULT_VOLUME));
    assert!(storage.s3["cloud"].no_metadata && !storage.s3["scratch"].no_metadata);
}

#[test]
fn only_managed_storages_mirror() {
    let result = load_with(
        "[storage]\nmirror_max_concurrent = 3\nmirror_max_bytes_per_sec = 500\n\
         [storage.local.nas]\npath = \"/n\"\nmode = \"managed\"\nauto_mirror = true\n\
         [storage.local.archive]\npath = \"/a\"\nauto_mirror = true\n\
         [storage.s3.cloud]\nbucket = \"b\"\nauto_mirror = true\n\
         [storage.s3.old]\nbucket = \"b\"\nmode = \"read_only\"\nauto_mirror = true\n",
        &[("DSOT_STORAGE_MIRROR_MAX_BYTES_PER_SEC", "1000")],
    );
    let refused = [
        "storage.local.archive.auto_mirror",
        "storage.s3.old.auto_mirror",
    ];
    assert_eq!(keys(&result), refused);
    let storage = &result.config.storage;
    assert_eq!(storage.auto_mirrored(), ["nas", "cloud"]);
    assert_eq!(storage.mirror_max_concurrent, 3);
    assert_eq!(storage.mirror_max_bytes_per_sec, 1000);
}

#[test]
fn mirroring_is_off_and_gentle_unless_configured() {
    for value in ["0", "9", "many"] {
        let result = load_with("", &[("DSOT_STORAGE_MIRROR_MAX_CONCURRENT", value)]);
        assert_eq!(keys(&result), ["storage.mirror_max_concurrent"]);
        let storage = &result.config.storage;
        assert_eq!(storage.mirror_max_concurrent, 1);
        assert_eq!(storage.mirror_max_bytes_per_sec, 0);
        assert!(storage.auto_mirrored().is_empty());
    }
}
