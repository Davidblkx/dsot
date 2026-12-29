-- Links a recording to its artist without needing a release.
ALTER TABLE recordings ADD COLUMN artist_id BLOB;
CREATE INDEX idx_recordings_artist_id ON recordings (artist_id);
