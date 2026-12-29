-- Synced: projections of sync_cells.
CREATE TABLE audio_assets (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    blake3 TEXT NOT NULL,
    recording_id BLOB,
    codec TEXT NOT NULL,
    bitrate_kbps INTEGER,
    sample_rate_hz INTEGER,
    channels INTEGER,
    duration_ms INTEGER,
    byte_size INTEGER NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_audio_assets_blake3 ON audio_assets (blake3);
CREATE INDEX idx_audio_assets_recording_id ON audio_assets (recording_id);

CREATE TABLE file_locations (
    seq INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    asset_id BLOB NOT NULL,
    backend_kind TEXT NOT NULL,
    backend_ref TEXT NOT NULL,
    locator TEXT NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX idx_file_locations_asset_id ON file_locations (asset_id);
CREATE INDEX idx_file_locations_backend ON file_locations (backend_kind, backend_ref);

-- Local to this device: never written to sync_cells.
CREATE TABLE local_files (
    volume_name TEXT NOT NULL, -- named volume or '_cache'
    rel_path TEXT NOT NULL, -- forward-slash relative path within the volume
    blake3 TEXT NOT NULL,
    source TEXT NOT NULL, -- 'volume' | 'cache'
    mtime_ms INTEGER NOT NULL,
    byte_size INTEGER NOT NULL,
    last_accessed_ms INTEGER NOT NULL,
    PRIMARY KEY (volume_name, rel_path)
) STRICT;
CREATE INDEX idx_local_files_blake3 ON local_files (blake3);
CREATE INDEX idx_local_files_source_lru ON local_files (source, last_accessed_ms);

CREATE TABLE file_pins (
    asset_id BLOB PRIMARY KEY,
    pinned_at_ms INTEGER NOT NULL
) STRICT;

-- Expected content of each volume's .dsot-volume marker, to notice when
-- another drive is mounted in its place.
CREATE TABLE local_volumes (
    volume_name TEXT PRIMARY KEY,
    volume_id TEXT NOT NULL
) STRICT;
