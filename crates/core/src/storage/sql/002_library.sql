-- Domain tables are projections of sync_cells and can always be rebuilt.
-- `seq` gives FTS5 a rowid that stays stable across VACUUM. References between
-- tables are soft: sync batches may arrive in any order.

CREATE TABLE artists (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    mbid TEXT,
    name TEXT NOT NULL,
    sort_name TEXT,
    disambiguation TEXT,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_artists_mbid ON artists (mbid);

CREATE VIRTUAL TABLE artists_fts USING fts5(name, sort_name, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER artists_fts_insert AFTER INSERT ON artists BEGIN
    INSERT INTO artists_fts (rowid, name, sort_name)
    SELECT new.seq, new.name, new.sort_name WHERE new.deleted = 0;
END;
CREATE TRIGGER artists_fts_update AFTER UPDATE ON artists BEGIN
    DELETE FROM artists_fts WHERE rowid = old.seq;
    INSERT INTO artists_fts (rowid, name, sort_name)
    SELECT new.seq, new.name, new.sort_name WHERE new.deleted = 0;
END;
CREATE TRIGGER artists_fts_delete AFTER DELETE ON artists BEGIN
    DELETE FROM artists_fts WHERE rowid = old.seq;
END;

CREATE TABLE artist_aliases (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    artist_id BLOB NOT NULL,
    name TEXT NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_artist_aliases_artist_id ON artist_aliases (artist_id);

CREATE TABLE release_groups (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    mbid TEXT,
    artist_id BLOB NOT NULL,
    title TEXT NOT NULL,
    primary_type TEXT,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_release_groups_mbid ON release_groups (mbid);
CREATE INDEX idx_release_groups_artist_id ON release_groups (artist_id);

CREATE VIRTUAL TABLE release_groups_fts USING fts5(title, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER release_groups_fts_insert AFTER INSERT ON release_groups BEGIN
    INSERT INTO release_groups_fts (rowid, title)
    SELECT new.seq, new.title WHERE new.deleted = 0;
END;
CREATE TRIGGER release_groups_fts_update AFTER UPDATE ON release_groups BEGIN
    DELETE FROM release_groups_fts WHERE rowid = old.seq;
    INSERT INTO release_groups_fts (rowid, title)
    SELECT new.seq, new.title WHERE new.deleted = 0;
END;
CREATE TRIGGER release_groups_fts_delete AFTER DELETE ON release_groups BEGIN
    DELETE FROM release_groups_fts WHERE rowid = old.seq;
END;

CREATE TABLE releases (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    mbid TEXT,
    release_group_id BLOB NOT NULL,
    title TEXT NOT NULL,
    barcode TEXT,
    release_date TEXT,
    format TEXT,
    label TEXT,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_releases_mbid ON releases (mbid);
CREATE INDEX idx_releases_release_group_id ON releases (release_group_id);

CREATE VIRTUAL TABLE releases_fts USING fts5(title, barcode, label, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER releases_fts_insert AFTER INSERT ON releases BEGIN
    INSERT INTO releases_fts (rowid, title, barcode, label)
    SELECT new.seq, new.title, new.barcode, new.label WHERE new.deleted = 0;
END;
CREATE TRIGGER releases_fts_update AFTER UPDATE ON releases BEGIN
    DELETE FROM releases_fts WHERE rowid = old.seq;
    INSERT INTO releases_fts (rowid, title, barcode, label)
    SELECT new.seq, new.title, new.barcode, new.label WHERE new.deleted = 0;
END;
CREATE TRIGGER releases_fts_delete AFTER DELETE ON releases BEGIN
    DELETE FROM releases_fts WHERE rowid = old.seq;
END;

CREATE TABLE recordings (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    mbid TEXT,
    title TEXT NOT NULL,
    duration_ms INTEGER,
    isrc TEXT,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_recordings_mbid ON recordings (mbid);

CREATE VIRTUAL TABLE recordings_fts USING fts5(title, isrc, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER recordings_fts_insert AFTER INSERT ON recordings BEGIN
    INSERT INTO recordings_fts (rowid, title, isrc)
    SELECT new.seq, new.title, new.isrc WHERE new.deleted = 0;
END;
CREATE TRIGGER recordings_fts_update AFTER UPDATE ON recordings BEGIN
    DELETE FROM recordings_fts WHERE rowid = old.seq;
    INSERT INTO recordings_fts (rowid, title, isrc)
    SELECT new.seq, new.title, new.isrc WHERE new.deleted = 0;
END;
CREATE TRIGGER recordings_fts_delete AFTER DELETE ON recordings BEGIN
    DELETE FROM recordings_fts WHERE rowid = old.seq;
END;

CREATE TABLE tracks (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    mbid TEXT,
    release_id BLOB NOT NULL,
    recording_id BLOB NOT NULL,
    disc_number INTEGER NOT NULL,
    position INTEGER NOT NULL,
    title TEXT NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_tracks_mbid ON tracks (mbid);
CREATE INDEX idx_tracks_release_id ON tracks (release_id);
CREATE INDEX idx_tracks_recording_id ON tracks (recording_id);

CREATE VIRTUAL TABLE tracks_fts USING fts5(title, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER tracks_fts_insert AFTER INSERT ON tracks BEGIN
    INSERT INTO tracks_fts (rowid, title)
    SELECT new.seq, new.title WHERE new.deleted = 0;
END;
CREATE TRIGGER tracks_fts_update AFTER UPDATE ON tracks BEGIN
    DELETE FROM tracks_fts WHERE rowid = old.seq;
    INSERT INTO tracks_fts (rowid, title)
    SELECT new.seq, new.title WHERE new.deleted = 0;
END;
CREATE TRIGGER tracks_fts_delete AFTER DELETE ON tracks BEGIN
    DELETE FROM tracks_fts WHERE rowid = old.seq;
END;

CREATE TABLE inbox_items (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    content TEXT NOT NULL,
    status TEXT,
    resolved_id BLOB,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE VIRTUAL TABLE inbox_items_fts USING fts5(content, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER inbox_items_fts_insert AFTER INSERT ON inbox_items BEGIN
    INSERT INTO inbox_items_fts (rowid, content)
    SELECT new.seq, new.content WHERE new.deleted = 0;
END;
CREATE TRIGGER inbox_items_fts_update AFTER UPDATE ON inbox_items BEGIN
    DELETE FROM inbox_items_fts WHERE rowid = old.seq;
    INSERT INTO inbox_items_fts (rowid, content)
    SELECT new.seq, new.content WHERE new.deleted = 0;
END;
CREATE TRIGGER inbox_items_fts_delete AFTER DELETE ON inbox_items BEGIN
    DELETE FROM inbox_items_fts WHERE rowid = old.seq;
END;

CREATE TABLE paired_devices (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    endpoint_id TEXT NOT NULL,
    name TEXT NOT NULL,
    last_seen_ms INTEGER,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_paired_devices_endpoint_id ON paired_devices (endpoint_id);
