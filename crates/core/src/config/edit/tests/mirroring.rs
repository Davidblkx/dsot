use super::*;

#[test]
fn mirroring_is_edited() {
    let setup = Setup::new(TEXT);
    let patch = json!({ "storage": {
        "mirror_max_concurrent": 2,
        "mirror_max_bytes_per_sec": 1_000_000,
        "local": { "big": { "auto_mirror": true } },
        "s3": { "old": { "auto_mirror": true } },
    } });
    let storage = setup.apply(patch).unwrap().config.storage;
    assert_eq!(storage.auto_mirrored(), ["big", "old"]);
    assert_eq!(storage.mirror_max_concurrent, 2);
    assert_eq!(storage.mirror_max_bytes_per_sec, 1_000_000);

    let before = setup.text();
    for refused in [
        json!({ "local": { "big": { "mode": "read_only" } } }),
        json!({ "mirror_max_concurrent": 9 }),
    ] {
        let error = setup.apply(json!({ "storage": refused })).unwrap_err();
        assert!(matches!(error, DsotError::ConfigRejected(_)), "{error}");
    }
    assert_eq!(setup.text(), before);
}
