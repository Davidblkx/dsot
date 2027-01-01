//! Editions that play the files of another release.

use std::collections::HashSet;

use serde::Deserialize;

use super::library::LibraryService;
use super::writes::Batch;
use crate::error::{DsotError, Result};
use crate::model::{
    EntityId, EntityKind, ExternalId, Mbid, Recording, Release, ReleaseGroup, Track,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VirtualTrackInput {
    pub disc_number: u32,
    pub position: u32,
    pub title: String,
    /// The recording to play. Without one, the track is listed but silent.
    #[serde(default)]
    pub recording_id: Option<EntityId>,
    /// Only for tracks without a recording.
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

/// An edition to add to the album of a release.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CreateVirtualEditionRequest {
    pub title: String,
    pub release_date: Option<String>,
    pub country: Option<String>,
    pub format: Option<String>,
    pub label: Option<String>,
    pub barcode: Option<String>,
    pub mbid: Option<Mbid>,
    /// Name of the catalog that the edition is from.
    pub provider: Option<String>,
    /// Its id there.
    pub external_id: Option<String>,
    pub tracks: Vec<VirtualTrackInput>,
    /// Open this edition for the album from now on.
    pub set_as_default: bool,
}

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(DsotError::InvalidInput(message.into()))
}

fn filled(what: &str, text: &str) -> Result<String> {
    match text.trim() {
        "" => invalid(format!("{what} must not be empty")),
        text => Ok(text.to_string()),
    }
}

fn optional(text: Option<&String>) -> Option<String> {
    let text = text?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

impl LibraryService<'_> {
    /// Whether the library has a release of a catalog, virtual or not.
    pub fn has_catalog_release(
        &self,
        mbid: Option<Mbid>,
        provider: &str,
        external_id: &str,
    ) -> Result<bool> {
        if let Some(mbid) = mbid
            && self.find_by_mbid::<Release>(mbid)?.is_some()
        {
            return Ok(true);
        }
        let found = self.find_by_external_id::<Release>(provider, external_id)?;
        Ok(found.is_some())
    }

    /// Add an edition whose tracks are recordings that are there already, so
    /// no file is copied. All of it is saved, or nothing.
    pub fn create_virtual_edition(
        &mut self,
        source: EntityId,
        request: &CreateVirtualEditionRequest,
    ) -> Result<Release> {
        let source: Release = self.require(source)?;
        if source.is_virtual() {
            return invalid("a virtual edition has no files of its own; use its original");
        }
        let mut group: ReleaseGroup = self.require(source.release_group_id)?;
        let release = Release {
            mbid: request.mbid,
            release_date: optional(request.release_date.as_ref()),
            country: optional(request.country.as_ref()),
            format: optional(request.format.as_ref()),
            label: optional(request.label.as_ref()),
            barcode: optional(request.barcode.as_ref()),
            derived_from_release_id: Some(source.id),
            ..Release::new(group.id, filled("the title", &request.title)?)
        };
        let mut batch = Batch::default();
        batch.put(self, &release)?;
        if let Some(id) = self.id_of_new_edition(&release, request)? {
            batch.put(self, &id)?;
        }
        self.add_virtual_tracks(&mut batch, &release, &group, &request.tracks)?;
        if request.set_as_default {
            group.default_release_id = Some(release.id);
            batch.put(self, &group)?;
        }
        self.save(batch)?;
        Ok(release)
    }

    /// Fails if the library has the edition, as its id must lead to one only.
    fn id_of_new_edition(
        &self,
        release: &Release,
        request: &CreateVirtualEditionRequest,
    ) -> Result<Option<ExternalId>> {
        let provider = optional(request.provider.as_ref()).map(|name| name.to_lowercase());
        let id = match (provider, optional(request.external_id.as_ref())) {
            (Some(provider), Some(id)) => Some((provider, id)),
            (None, None) => None,
            _ => return invalid("a catalog and an id there only work together"),
        };
        let (provider, external_id) = id.clone().unwrap_or_default();
        if self.has_catalog_release(release.mbid, &provider, &external_id)? {
            return invalid("this edition is in the library already");
        }
        let kind = EntityKind::Release;
        Ok(id.map(|(provider, id)| ExternalId::new(kind, release.id, provider, id)))
    }

    fn add_virtual_tracks(
        &self,
        batch: &mut Batch,
        release: &Release,
        group: &ReleaseGroup,
        tracks: &[VirtualTrackInput],
    ) -> Result<()> {
        if tracks.is_empty() {
            return invalid("an edition needs at least one track");
        }
        let mut places = HashSet::new();
        for input in tracks {
            let (disc_number, position) = (input.disc_number, input.position);
            if !places.insert((disc_number, position)) {
                return invalid(format!("there are two tracks {disc_number}-{position}"));
            }
            let title = filled("the title of a track", &input.title)?;
            let recording = match input.recording_id {
                Some(id) => self.require::<Recording>(id)?.id,
                None => {
                    let recording = Recording {
                        artist_id: Some(group.artist_id),
                        duration_ms: input.duration_ms,
                        ..Recording::new(title.as_str())
                    };
                    batch.put(self, &recording)?;
                    recording.id
                }
            };
            let track = Track {
                disc_number,
                ..Track::new(release.id, recording, position, title)
            };
            batch.put(self, &track)?;
        }
        Ok(())
    }
}
