-- Synced: ids of catalog entities at online catalogs.
CREATE TABLE external_ids (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    entity_kind TEXT NOT NULL,
    entity_id BLOB NOT NULL,
    provider TEXT NOT NULL,
    external_id TEXT NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_external_ids_lookup ON external_ids (entity_kind, provider, external_id);
CREATE INDEX idx_external_ids_entity ON external_ids (entity_kind, entity_id);
