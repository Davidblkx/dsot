-- Playlists, and the queues that devices play. Which queue is active on this
-- device is in `meta`, as it is not synced.
CREATE TABLE playlists (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    name TEXT NOT NULL,
    description TEXT,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE VIRTUAL TABLE playlists_fts USING fts5(name, description, tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER playlists_fts_insert AFTER INSERT ON playlists BEGIN
    INSERT INTO playlists_fts (rowid, name, description)
    SELECT new.seq, new.name, new.description WHERE new.deleted = 0;
END;
CREATE TRIGGER playlists_fts_update AFTER UPDATE ON playlists BEGIN
    DELETE FROM playlists_fts WHERE rowid = old.seq;
    INSERT INTO playlists_fts (rowid, name, description)
    SELECT new.seq, new.name, new.description WHERE new.deleted = 0;
END;
CREATE TRIGGER playlists_fts_delete AFTER DELETE ON playlists BEGIN
    DELETE FROM playlists_fts WHERE rowid = old.seq;
END;

-- Items are in the order of `position`, so moving one only changes that one.
CREATE TABLE playlist_items (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    playlist_id BLOB NOT NULL,
    recording_id BLOB NOT NULL,
    position REAL NOT NULL,
    added_at_ms INTEGER NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_playlist_items_playlist ON playlist_items (playlist_id, position);

CREATE TABLE queues (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    name TEXT,
    device_id TEXT NOT NULL,
    device_name TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    live INTEGER NOT NULL DEFAULT 0,
    active_item_id BLOB,
    loop_mode TEXT NOT NULL DEFAULT 'off',
    source_playlist_id BLOB,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_queues_updated ON queues (updated_at_ms);

CREATE TABLE queue_items (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    queue_id BLOB NOT NULL,
    recording_id BLOB NOT NULL,
    position REAL NOT NULL,
    added_at_ms INTEGER NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_queue_items_queue ON queue_items (queue_id, position);
