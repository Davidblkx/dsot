//! MusicBrainz search and import.
//!
//! MBIDs only anchor entities to the catalog: imported entities keep their own
//! internal ids, and importing again updates them in place.

mod import;
mod search;

use std::future::Future;

use music_brainz::entities as mb;
use music_brainz::error::MusicBrainzError;

pub(crate) use import::{album_type, formats, position};
pub use import::{import_artist, import_recording, import_release, import_release_group};
pub use search::{CatalogKind, SearchHit, search};

use crate::config::MusicBrainzConfig;
use crate::error::Result;
use crate::model::Mbid;

const DEFAULT_CONTACT: &str = "https://github.com/Davidblkx/dsot";

/// Source of catalog data, replaceable by fixtures in tests.
pub trait MusicBrainzProvider: Send + Sync {
    /// Artist with aliases.
    fn artist(&self, mbid: Mbid) -> impl Future<Output = Result<mb::Artist>> + Send;
    /// Release group with artist credits.
    fn release_group(&self, mbid: Mbid) -> impl Future<Output = Result<mb::ReleaseGroup>> + Send;
    /// Release with artist credits, release group, labels, media and recordings.
    fn release(&self, mbid: Mbid) -> impl Future<Output = Result<mb::Release>> + Send;
    /// Recording with ISRCs.
    fn recording(&self, mbid: Mbid) -> impl Future<Output = Result<mb::Recording>> + Send;
}

/// The MusicBrainz web service, through the shared rate-limited client.
#[derive(Debug, Clone, Copy)]
pub struct LiveProvider(());

impl LiveProvider {
    /// The contact is sent in the User-Agent, as MusicBrainz requires. Only the
    /// first call in a process applies the configuration.
    pub fn new(config: &MusicBrainzConfig) -> Result<Self> {
        if let Some(url) = &config.base_url {
            match music_brainz::init_base_url(url) {
                Ok(()) | Err(MusicBrainzError::BaseUrlAlreadyInitialized) => {}
                Err(error) => return Err(error.into()),
            }
        }
        let contact = config.contact.as_deref().unwrap_or(DEFAULT_CONTACT);
        match music_brainz::init_user_agent("dsot", crate::CORE_VERSION, contact) {
            Ok(()) | Err(MusicBrainzError::UserAgentAlreadyInitialized) => Ok(Self(())),
            Err(error) => Err(error.into()),
        }
    }
}

impl MusicBrainzProvider for LiveProvider {
    async fn artist(&self, mbid: Mbid) -> Result<mb::Artist> {
        let mut lookup = mb::Artist::lookup(&mbid.to_string());
        Ok(lookup.inc_aliases().execute().await?)
    }

    async fn release_group(&self, mbid: Mbid) -> Result<mb::ReleaseGroup> {
        let mut lookup = mb::ReleaseGroup::lookup(&mbid.to_string());
        Ok(lookup.inc_artists().execute().await?)
    }

    async fn release(&self, mbid: Mbid) -> Result<mb::Release> {
        let mut lookup = mb::Release::lookup(&mbid.to_string());
        lookup
            .inc_artists()
            .inc_artist_credits()
            .inc_release_groups()
            .inc_labels()
            .inc_media()
            .inc_recordings()
            .inc_isrcs();
        Ok(lookup.execute().await?)
    }

    async fn recording(&self, mbid: Mbid) -> Result<mb::Recording> {
        let mut lookup = mb::Recording::lookup(&mbid.to_string());
        Ok(lookup.inc_isrcs().execute().await?)
    }
}

#[cfg(test)]
mod tests;
