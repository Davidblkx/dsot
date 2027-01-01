//! The configured catalogs in the order they are tried.

use std::sync::Arc;

use serde::Serialize;

use super::discogs::TOKEN_HINT;
use super::{
    CatalogProvider, DEEZER, DISCOGS, DeezerCatalogProvider, DiscogsCatalogProvider, MUSICBRAINZ,
    MusicBrainzCatalogProvider,
};
use crate::config::DsotConfig;
use crate::error::{DsotError, Result};
use crate::model::Mbid;
use crate::musicbrainz::LiveProvider;

/// Whether a catalog is used, and if not, why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderStatus {
    pub name: String,
    /// Part of the chain, as far as the configuration is concerned.
    pub enabled: bool,
    /// Tried for every album.
    pub available: bool,
    pub reason: Option<String>,
}

#[derive(Clone)]
struct Entry {
    status: ProviderStatus,
    /// Can be set for catalogs that are only used when named.
    provider: Option<Arc<dyn CatalogProvider>>,
}

#[derive(Clone)]
pub struct ProviderChain {
    entries: Vec<Entry>,
}

impl ProviderChain {
    /// A chain of these providers, all of them available.
    pub fn new(providers: impl IntoIterator<Item = Arc<dyn CatalogProvider>>) -> Self {
        let entries = providers.into_iter().map(|provider| Entry {
            status: ProviderStatus {
                name: provider.name().to_string(),
                enabled: true,
                available: true,
                reason: None,
            },
            provider: Some(provider),
        });
        Self {
            entries: entries.collect(),
        }
    }

    pub fn from_config(config: &DsotConfig) -> Self {
        let listed = &config.catalog.providers;
        let mut entries: Vec<_> = listed.iter().map(|name| entry(name, config)).collect();
        for name in [DEEZER, MUSICBRAINZ, DISCOGS] {
            if listed.iter().any(|listed| listed == name) {
                continue;
            }
            let mut entry = entry(name, config);
            entry.status.enabled = false;
            entry.status.available = false;
            let reason = "not in `catalog.providers`; only used when named".to_string();
            entry.status.reason.get_or_insert(reason);
            entries.push(entry);
        }
        Self { entries }
    }

    /// Every known catalog, the ones in the chain first.
    pub fn status(&self) -> Vec<ProviderStatus> {
        self.entries.iter().map(|e| e.status.clone()).collect()
    }

    /// The available catalogs in the order to try them.
    pub fn providers(&self) -> impl Iterator<Item = &dyn CatalogProvider> {
        let available = self.entries.iter().filter(|entry| entry.status.available);
        available.filter_map(|entry| entry.provider.as_deref())
    }

    /// A catalog by name, even if it is not in the chain.
    pub fn get(&self, name: &str) -> Result<&dyn CatalogProvider> {
        self.usable(name).map(|provider| &**provider)
    }

    /// A chain of only the named catalog.
    pub fn only(&self, name: &str) -> Result<Self> {
        Ok(Self::new([self.usable(name)?.clone()]))
    }

    /// This chain without one of its catalogs.
    pub(crate) fn without(mut self, name: &str) -> Self {
        self.entries.retain(|entry| entry.status.name != name);
        self
    }

    /// The catalog and the id there that a reference means. With a catalog
    /// given, the id can stand alone.
    pub fn resolve(
        &self,
        provider: Option<&str>,
        reference: &str,
    ) -> Result<(&dyn CatalogProvider, String)> {
        let Some(name) = provider else {
            let (name, id) = parse_release_ref(reference)?;
            return Ok((self.get(&name)?, id));
        };
        let provider = self.get(name)?;
        if !reference.contains(':') {
            return Ok((provider, reference.trim().to_string()));
        }
        let (other, id) = parse_release_ref(reference)?;
        if other == provider.name() {
            return Ok((provider, id));
        }
        let message = format!("{reference} is not a release of {}", provider.name());
        Err(DsotError::InvalidId(message))
    }

    fn usable(&self, name: &str) -> Result<&Arc<dyn CatalogProvider>> {
        let name = canonical_name(name);
        let error = |message: String| DsotError::Catalog {
            provider: name.clone(),
            message,
        };
        let entry = self.entries.iter().find(|entry| entry.status.name == name);
        let entry = entry.ok_or_else(|| {
            let known: Vec<_> = self.entries.iter().map(|e| &*e.status.name).collect();
            error(format!("unknown catalog, expected {}", known.join(", ")))
        })?;
        let reason = || entry.status.reason.clone().unwrap_or_default();
        entry.provider.as_ref().ok_or_else(|| error(reason()))
    }
}

fn entry(name: &str, config: &DsotConfig) -> Entry {
    let is_disabled = match name {
        DEEZER => !config.catalog.deezer.enabled,
        DISCOGS => !config.catalog.discogs.enabled,
        _ => false,
    };
    let provider = if is_disabled {
        Err("disabled in the configuration".to_string())
    } else {
        connect(name, config)
    };
    let (provider, reason) = match provider {
        Ok(provider) => (Some(provider), None),
        Err(reason) => (None, Some(reason)),
    };
    Entry {
        status: ProviderStatus {
            name: name.to_string(),
            enabled: !is_disabled,
            available: provider.is_some(),
            reason,
        },
        provider,
    }
}

fn connect(
    name: &str,
    config: &DsotConfig,
) -> std::result::Result<Arc<dyn CatalogProvider>, String> {
    match name {
        DEEZER => Ok(Arc::new(DeezerCatalogProvider::new(&config.catalog.deezer))),
        DISCOGS => {
            let discogs = DiscogsCatalogProvider::new(&config.catalog.discogs);
            if !discogs.is_configured() {
                return Err(TOKEN_HINT.to_string());
            }
            Ok(Arc::new(discogs))
        }
        MUSICBRAINZ => {
            let live = LiveProvider::new(&config.musicbrainz).map_err(|e| e.to_string())?;
            Ok(Arc::new(MusicBrainzCatalogProvider::new(live)))
        }
        _ => Err("unknown catalog".to_string()),
    }
}

fn canonical_name(name: &str) -> String {
    match name.trim().to_lowercase().as_str() {
        "mb" => MUSICBRAINZ.to_string(),
        name => name.to_string(),
    }
}

/// Split `deezer:302127` into the name of a catalog and an id there. An MBID
/// can stand alone.
pub fn parse_release_ref(input: &str) -> Result<(String, String)> {
    let input = input.trim();
    if input.parse::<Mbid>().is_ok() {
        return Ok((MUSICBRAINZ.to_string(), input.to_string()));
    }
    match input.split_once(':') {
        Some((name, id)) if !name.trim().is_empty() && !id.trim().is_empty() => {
            Ok((canonical_name(name), id.trim().to_string()))
        }
        _ => Err(DsotError::InvalidId(format!(
            "\"{input}\" is not a release of a catalog, such as deezer:302127"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigLoadOptions, Secret, load};

    fn config() -> DsotConfig {
        load(&ConfigLoadOptions::default()).unwrap().config
    }

    fn names(chain: &ProviderChain) -> Vec<&str> {
        chain.providers().map(CatalogProvider::name).collect()
    }

    #[test]
    fn unusable_catalogs_are_left_out_with_a_reason() {
        let mut config = config();
        let chain = ProviderChain::from_config(&config);
        assert_eq!(names(&chain), ["deezer", "musicbrainz"]);
        let discogs = chain.status().pop().unwrap();
        assert!(discogs.enabled && !discogs.available);
        assert!(discogs.reason.unwrap().contains("DSOT_DISCOGS_TOKEN"));
        let error = chain.get("Discogs").err().unwrap().to_string();
        assert!(error.contains("DSOT_DISCOGS_TOKEN"), "{error}");

        config.catalog.providers = vec!["discogs".into(), "deezer".into()];
        config.catalog.discogs.token = Some(Secret::new("t"));
        config.catalog.deezer.enabled = false;
        let chain = ProviderChain::from_config(&config);
        assert_eq!(names(&chain), ["discogs"]);
        let status: Vec<_> = chain
            .status()
            .into_iter()
            .map(|s| (s.name, s.enabled, s.available))
            .collect();
        let expected = [
            ("discogs", true, true),
            ("deezer", false, false),
            ("musicbrainz", false, false),
        ];
        assert_eq!(status, expected.map(|(n, e, a)| (n.to_string(), e, a)));
        assert!(chain.get("deezer").is_err() && chain.get("bogus").is_err());
        assert_eq!(names(&chain.only("mb").unwrap()), ["musicbrainz"]);
    }

    #[test]
    fn releases_are_named_with_their_catalog() {
        const MBID: &str = "591f767a-b046-3671-afc7-aaea3804dc49";
        for (input, provider, id) in [
            ("deezer:302127", "deezer", "302127"),
            (" Discogs: 249504", "discogs", "249504"),
            (&format!("mb:{MBID}"), "musicbrainz", MBID),
            (&format!("musicbrainz:{MBID}"), "musicbrainz", MBID),
            (MBID, "musicbrainz", MBID),
        ] {
            let parsed = parse_release_ref(input).unwrap();
            assert_eq!((parsed.0.as_str(), parsed.1.as_str()), (provider, id));
        }
        for invalid in ["", "302127", "deezer:", ":1"] {
            assert!(parse_release_ref(invalid).is_err(), "{invalid}");
        }
    }
}
