CREATE TABLE sync_cells (
    table_name  TEXT NOT NULL,
    row_id      BLOB NOT NULL,
    col_name    TEXT NOT NULL,
    value       BLOB NOT NULL,
    hlc         TEXT NOT NULL,
    PRIMARY KEY (table_name, row_id, col_name)
) STRICT;
CREATE INDEX idx_sync_cells_hlc ON sync_cells (hlc);

CREATE TABLE sync_merkle (
    prefix TEXT PRIMARY KEY,
    hash   BLOB NOT NULL
) STRICT;
