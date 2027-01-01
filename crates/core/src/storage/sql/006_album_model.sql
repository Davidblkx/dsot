-- Albums with an original year and a preferred edition, editions made from the
-- files of another one, composers and album contributors.
ALTER TABLE release_groups ADD COLUMN first_release_year INTEGER;
ALTER TABLE release_groups ADD COLUMN default_release_id BLOB;
ALTER TABLE releases ADD COLUMN derived_from_release_id BLOB;
ALTER TABLE releases ADD COLUMN country TEXT;

CREATE TABLE composers (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    mbid TEXT,
    name TEXT NOT NULL,
    sort_name TEXT,
    disambiguation TEXT,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_composers_mbid ON composers (mbid);

CREATE VIRTUAL TABLE composers_fts USING fts5(name, sort_name, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER composers_fts_insert AFTER INSERT ON composers BEGIN
    INSERT INTO composers_fts (rowid, name, sort_name)
    SELECT new.seq, new.name, new.sort_name WHERE new.deleted = 0;
END;
CREATE TRIGGER composers_fts_update AFTER UPDATE ON composers BEGIN
    DELETE FROM composers_fts WHERE rowid = old.seq;
    INSERT INTO composers_fts (rowid, name, sort_name)
    SELECT new.seq, new.name, new.sort_name WHERE new.deleted = 0;
END;
CREATE TRIGGER composers_fts_delete AFTER DELETE ON composers BEGIN
    DELETE FROM composers_fts WHERE rowid = old.seq;
END;

CREATE TABLE release_group_composers (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    release_group_id BLOB NOT NULL,
    composer_id BLOB NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_release_group_composers_group ON release_group_composers (release_group_id);
CREATE INDEX idx_release_group_composers_composer ON release_group_composers (composer_id);

CREATE TABLE release_group_contributors (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    release_group_id BLOB NOT NULL,
    artist_id BLOB NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_release_group_contributors_group ON release_group_contributors (release_group_id);
CREATE INDEX idx_release_group_contributors_artist ON release_group_contributors (artist_id);
