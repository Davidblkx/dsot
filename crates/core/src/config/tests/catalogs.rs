use super::*;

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
