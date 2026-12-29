//! Ids of catalog entities at online catalogs.

use rusqlite::{OptionalExtension, params};

use super::entities::MbidEntity;
use super::library::LibraryService;
use crate::error::{DsotError, Result};
use crate::model::{EntityId, EntityKind, ExternalId};

/// Canonical form of a provider name and an id there.
fn normalized(provider: &str, external_id: &str) -> (String, String) {
    let provider = provider.trim().to_ascii_lowercase();
    (provider, external_id.trim().to_string())
}

impl LibraryService<'_> {
    /// The oldest entity with this id at a provider.
    pub fn find_by_external_id<E: MbidEntity>(
        &self,
        provider: &str,
        external_id: &str,
    ) -> Result<Option<E>> {
        let (provider, external_id) = normalized(provider, external_id);
        let sql = format!(
            "SELECT e.* FROM external_ids x JOIN {} e ON e.id = x.entity_id
             WHERE x.entity_kind = ?1 AND x.provider = ?2 AND x.external_id = ?3
                 AND x.deleted = 0 AND e.deleted = 0
             ORDER BY e.id LIMIT 1",
            E::TABLE
        );
        let mut statement = self.store.conn.prepare_cached(&sql)?;
        let kind = E::KIND;
        let params = params![kind.as_str(), provider, external_id];
        Ok(statement.query_row(params, E::from_row).optional()?)
    }

    /// Record the id of an entity at a provider, unless it is known.
    pub fn register_external_id(
        &mut self,
        kind: EntityKind,
        entity_id: EntityId,
        provider: &str,
        external_id: &str,
    ) -> Result<ExternalId> {
        let (provider, external_id) = normalized(provider, external_id);
        if provider.is_empty() || external_id.is_empty() {
            let message = "an external id needs a provider and a value";
            return Err(DsotError::InvalidId(message.to_string()));
        }
        let mut known = self.external_ids_of(&kind, entity_id)?.into_iter();
        if let Some(known) = known.find(|x| x.provider == provider && x.external_id == external_id)
        {
            return Ok(known);
        }
        let new = ExternalId::new(kind, entity_id, provider, external_id);
        self.put(&new)?;
        Ok(new)
    }

    pub fn external_ids_of(
        &self,
        kind: &EntityKind,
        entity_id: EntityId,
    ) -> Result<Vec<ExternalId>> {
        self.select(
            "entity_kind = ?1 AND entity_id = ?2 AND deleted = 0",
            &[&kind.as_str(), &entity_id],
        )
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use crate::error::DsotError;
    use crate::model::{Artist, EntityId, EntityKind, ExternalId, Release};
    use crate::storage::DsotStore;
    use crate::sync::NodeId;

    #[test]
    fn external_ids_are_registered_once_and_can_be_deleted() {
        let mut store = DsotStore::open_in_memory(Uuid::new_v4(), NodeId::new([1; 8])).unwrap();
        let release = Release::new(EntityId::new(), "Trust");
        store.library().put(&release).unwrap();
        let mut register = |provider: &str, id: &str| {
            let mut library = store.library();
            library.register_external_id(EntityKind::Release, release.id, provider, id)
        };
        let discogs = register("discogs", "249504").unwrap();
        assert_eq!(register(" Discogs", "249504 ").unwrap(), discogs);
        register("musicbrainz", "x").unwrap();
        for (provider, id) in [("", "1"), ("deezer", " ")] {
            let error = register(provider, id).unwrap_err();
            assert!(matches!(error, DsotError::InvalidId(_)));
        }

        let mut library = store.library();
        let kind = EntityKind::Release;
        assert_eq!(library.external_ids_of(&kind, release.id).unwrap().len(), 2);
        let find = |library: &super::LibraryService<'_>| {
            library.find_by_external_id::<Release>("DISCOGS", "249504")
        };
        assert_eq!(find(&library).unwrap(), Some(release.clone()));
        // Ids are only unique among entities of one kind.
        let artist = library.find_by_external_id::<Artist>("discogs", "249504");
        assert_eq!(artist.unwrap(), None);

        library.delete::<ExternalId>(discogs.id).unwrap();
        assert_eq!(find(&library).unwrap(), None);
        assert_eq!(library.external_ids_of(&kind, release.id).unwrap().len(), 1);
        let again = library.register_external_id(kind, release.id, "discogs", "249504");
        assert_ne!(again.unwrap().id, discogs.id);
        library.delete::<Release>(release.id).unwrap();
        assert_eq!(find(&library).unwrap(), None);
    }
}
