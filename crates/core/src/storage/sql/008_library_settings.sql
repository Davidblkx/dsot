-- Settings that all devices share. The id follows from the key, so that every
-- device writes to the same row.
CREATE TABLE library_settings (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    setting_key TEXT NOT NULL,
    value_json TEXT,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_library_settings_key ON library_settings (setting_key);
