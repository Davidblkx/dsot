//! Completes an artist with what was found elsewhere.

use serde::{Deserialize, Serialize};

use super::folded;
use crate::error::{DsotError, Result};
use crate::model::{Artist, ArtistAlias, EntityId, EntityKind, ExternalId, Mbid};
use crate::storage::LibraryService;
use crate::storage::writes::Batch;

/// The id of an artist at a catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalIdInput {
    pub provider: String,
    pub external_id: String,
}

/// What to change about an artist. Fields left out stay as they are; empty
/// text clears an optional field.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnrichArtistRequest {
    /// The old name becomes an alias, as files may still have it.
    pub name: Option<String>,
    pub sort_name: Option<String>,
    pub disambiguation: Option<String>,
    pub mbid: Option<Mbid>,
    /// Blank names and those that the artist has already are ignored.
    pub add_aliases: Vec<String>,
    pub external_id: Option<ExternalIdInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnrichArtistReport {
    pub artist: Artist,
    pub aliases_added: usize,
    pub external_id_added: bool,
}

fn filled(what: &str, text: &str) -> Result<String> {
    match text.trim() {
        "" => Err(DsotError::InvalidInput(format!("{what} must not be empty"))),
        text => Ok(text.to_string()),
    }
}

/// The new text, or none if it is blank. Without one, the old text.
fn changed(old: Option<String>, new: Option<&String>) -> Option<String> {
    match new.map(|new| new.trim()) {
        None => old,
        Some("") => None,
        Some(new) => Some(new.to_string()),
    }
}

impl LibraryService<'_> {
    /// Save all of the changes, or nothing.
    pub fn enrich_artist(
        &mut self,
        id: EntityId,
        request: &EnrichArtistRequest,
    ) -> Result<EnrichArtistReport> {
        let old: Artist = self.require(id)?;
        let name = request.name.as_ref();
        let name = name.map(|name| filled("the name", name)).transpose()?;
        let artist = Artist {
            name: name.unwrap_or_else(|| old.name.clone()),
            sort_name: changed(old.sort_name.clone(), request.sort_name.as_ref()),
            disambiguation: changed(old.disambiguation.clone(), request.disambiguation.as_ref()),
            mbid: request.mbid.or(old.mbid),
            ..old
        };
        let mut batch = Batch::default();
        batch.put(self, &artist)?;

        let mut names: std::collections::HashSet<_> = self
            .aliases_of(id)?
            .iter()
            .map(|alias| folded(&alias.name))
            .collect();
        names.extend([String::new(), folded(&artist.name)]);
        let mut aliases_added = 0;
        for name in std::iter::once(&old.name).chain(&request.add_aliases) {
            if names.insert(folded(name)) {
                batch.put(self, &ArtistAlias::new(id, name.trim()))?;
                aliases_added += 1;
            }
        }
        let new_id = self.new_external_id(id, request.external_id.as_ref())?;
        if let Some(new_id) = &new_id {
            batch.put(self, new_id)?;
        }
        self.save(batch)?;
        Ok(EnrichArtistReport {
            artist,
            aliases_added,
            external_id_added: new_id.is_some(),
        })
    }

    /// `None` if it is known already.
    fn new_external_id(
        &self,
        artist: EntityId,
        input: Option<&ExternalIdInput>,
    ) -> Result<Option<ExternalId>> {
        let Some(input) = input else {
            return Ok(None);
        };
        let provider = filled("the provider", &input.provider)?.to_ascii_lowercase();
        let external_id = filled("the external id", &input.external_id)?;
        let kind = EntityKind::Artist;
        let mut known = self.external_ids_of(&kind, artist)?.into_iter();
        if known.any(|x| x.provider == provider && x.external_id == external_id) {
            return Ok(None);
        }
        Ok(Some(ExternalId::new(kind, artist, provider, external_id)))
    }
}
