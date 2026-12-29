# Plan 001: Milestone 1 — Foundation, Library Organization, and Sync Engine

- **Status:** Draft
- **References:**
  - [README.md](../../README.md) (North Star & Milestone 1)
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../docs/adr/002-configuration.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../docs/adr/003-runtime-and-node-topology.md)

## Goal

Deliver Milestone 1 end-to-end: **library organization and reliable peer-to-peer metadata synchronization between two `dsot-cli` nodes over Iroh**, built on top of resilient TOML configuration, a clean domain model, and a single-SQLite Cell-Level LWW sync engine designed for mixed-version schema evolution from day one.

### Definition of Done

1. A user can initialize a device (`dsot init`), inspect/validate `config.toml` (`dsot config show` / `dsot config check`), and organize a library from the CLI (artists, release groups, releases, recordings, tracks, inbox items, FTS5 search, and MusicBrainz search/import).
2. Two CLI nodes with separate `data_dir` directories can pair via Iroh (`EndpointId`), share a `library_id`, and bidirectionally sync all metadata changes over Iroh.
3. Automated tests prove:
   - Offline concurrent edits to different fields of the same entity merge without data loss.
   - Tombstones (`_deleted = 1`) never resurrect after reconnect.
   - Mixed-version sync works end-to-end: an older-schema node preserves unknown tables/columns verbatim in `sync_cells`, converges to the exact same Merkle root hash, relays them intact to a third newer node, and materializes them cleanly upon upgrade.
   - Mismatched `schema_epoch` cleanly refuses sync with an actionable error.
   - Excessively skewed remote clocks are rejected by the HLC drift guard.

### Explicit Non-Goals (Deferred to Later Milestones)

- Audio playback, streaming, or audio file scanning / `iroh-blobs` transfer (Milestones 2–3)
- S3 / Google Drive storage backends (Milestone 2)
- Playlists (Milestone 3)
- Physical media copy tracking and concerts/events (Milestone 4)
- Multi-user authentication/isolation or GUI/mobile apps (Milestone 4+)

---

## Phase 1: Device Configuration (`dsot-core::config` + `dsot config`)

**Modules:** `crates/core/src/config/`, `apps/cli/`

- Add `bakunin_config` and `sysdirs` to workspace dependencies and wire into `dsot-core`.
- Implement `DsotConfig` loading per [ADR 002](../../docs/adr/002-configuration.md):
  - Layers: built-in defaults → `<os_config_dir>/dsot/config.toml` → optional `--config <path>` → `DSOT_*` env vars.
  - Per-field resilient extraction returning `(DsotConfig, Vec<ConfigWarning>)`:
    - Missing keys take defaults silently.
    - Invalid field types/values record a `ConfigWarning` with exact key path and fall back **only for that field**.
    - Unknown keys record a `ConfigWarning` and remain accessible via `config.get_raw("path.to.key")`.
    - TOML syntax errors return `DsotError::ConfigSyntax { path, message }`.
  - Initial typed settings:
    - `data_dir: PathBuf` (defaults to `<os_data_dir>/dsot`)
    - `device.name: String` (defaults to hostname or `"dsot-device"`)
    - `log.level: LogLevel`, `log.file: Option<PathBuf>`
    - `network.enabled: bool`, `network.lazy: bool`, `network.headless: bool`, `network.relay_urls: Vec<String>` (empty → default Iroh public relays; non-empty → custom self-hosted `iroh-relay` URLs)
    - `musicbrainz.contact: Option<String>`
- Add CLI global `--config <path>` and `--data-dir <path>` overrides plus `dsot config init`, `dsot config show`, and `dsot config check` (strict validation, non-zero exit on any warning or error).

---

## Phase 2: Domain Model v1 (`dsot-core::model`)

**Modules:** `crates/core/src/model/`

Pure Rust domain types using `EntityId` (UUIDv7) primary keys and optional `Mbid` links, with zero SQL or transport coupling:

- `Artist`: `id`, `mbid: Option<Mbid>`, `name`, `sort_name: Option<String>`, `disambiguation: Option<String>`
- `ArtistAlias` (child entity so concurrent alias additions merge cleanly): `id`, `artist_id`, `name`
- `ReleaseGroup`: `id`, `mbid: Option<Mbid>`, `artist_id`, `title`, `primary_type: ReleaseGroupType` (`Album`, `Single`, `Ep`, `Broadcast`, `Live`, `Other`, `Unknown`, `Custom(String)`)
- `Release`: `id`, `mbid: Option<Mbid>`, `release_group_id`, `title`, `barcode: Option<String>`, `release_date: Option<String>` (ISO partial date `YYYY`, `YYYY-MM`, or `YYYY-MM-DD`, matching MusicBrainz), `format: Option<String>`, `label: Option<String>`
- `Recording`: `id`, `mbid: Option<Mbid>`, `title`, `duration_ms: Option<u64>`, `isrc: Option<String>`
- `Track`: `id`, `mbid: Option<Mbid>`, `release_id`, `recording_id`, `disc_number: u32`, `position: u32`, `title`
- `InboxItem`: `id`, `kind: InboxKind` (`Artist`, `Release`, `Track`, `Link`, `File`, `Note`), `content: String`, `status: InboxStatus` (`Pending`, `Resolved`, `Failed`), `resolved_id: Option<EntityId>`
- `PairedDevice` (synced registry of the owner's devices): `id`, `endpoint_id: String`, `name: String`, `last_seen_ms: Option<i64>`

> Note: Modeling `InboxItem` with explicit scalar columns (`kind`, `content`, `status`, `resolved_id`) instead of an opaque msgpack blob makes it natively cell-level syncable, searchable, and schema-evolvable.

---

## Phase 3: Single-SQLite Storage & Cell-Level LWW Sync Engine

**Modules:** `crates/core/src/storage/`, `crates/core/src/sync/`

### 3.1 Sync Primitives (`crates/core/src/sync/`)

- **`NodeId`**: 8-byte deterministic identifier derived from the device's Iroh public key (16 lowercase hex chars).
- **`Hlc`**: `(ts_ms: u64, counter: u16, node_id: NodeId)` with fixed-width sortable string encoding (`YYYY-MM-DDTHH:MM:SS.mmmZ-CCCC-NNNNNNNNNNNNNNNN`), `HlcClock::tick()` for local writes, and `HlcClock::receive(remote_hlc)` with `MAX_CLOCK_DRIFT` (default 5 min) enforcement.
- **`CellValue`**: Tagged canonical binary scalar (`Null`, `Int(i64)`, `Real(f64)`, `Text(String)`, `Blob(Vec<u8>)`) with strict encode/decode and `-0.0` / `NaN` normalization.
- **`SyncCell`**: `{ table_name: String, row_id: EntityId, col_name: String, value: CellValue, hlc: Hlc }`.
- **`MerkleTrie`**: Base-16 (or base-4) prefix trie over HLC timestamp prefix (`YYYYMMDDHHmm` / hex ms buckets) using 256-bit `BLAKE3` cell hashes combined with `XOR` (order-independent, `O(depth)` incremental updates on insert/overwrite, and deterministic full rebuild from `sync_cells`).

### 3.2 Single-SQLite Persistence (`crates/core/src/storage/`)

- Add `rusqlite` (`features = ["bundled"]`) and `blake3` to workspace dependencies.
- Open SQLite in `WAL` mode, `synchronous = NORMAL`, `temp_store = MEMORY`, `STRICT` tables, plus a lightweight versioned SQL migration runner (`meta` table storing `schema_migration_version`, `library_id`, `schema_epoch`, `last_hlc`).
- Enforce a single-owner lockfile (`<data_dir>/dsot.lock`) per `data_dir` so two local processes cannot simultaneously drive the same `device.key`, `HlcClock`, or Iroh `Endpoint` (see [ADR 003](../../docs/adr/003-runtime-and-node-topology.md)).
- Core sync tables:
  - `sync_cells(table_name, row_id, col_name, value, hlc)` with `PRIMARY KEY (table_name, row_id, col_name)` and `INDEX (hlc)`
  - `sync_merkle(prefix TEXT PRIMARY KEY, hash BLOB NOT NULL)`
- Domain projection tables + selective FTS5 virtual tables (with SQLite `AFTER INSERT/UPDATE/DELETE` triggers):
  - `artists` + `artists_fts(name, sort_name)`
  - `artist_aliases` (no FTS needed, or joined in search)
  - `release_groups` + `release_groups_fts(title)`
  - `releases` + `releases_fts(title, barcode, label)`
  - `recordings` + `recordings_fts(title, isrc)`
  - `tracks` + `tracks_fts(title)`
  - `inbox_items` + `inbox_items_fts(content)`
  - `paired_devices` (no FTS needed)
- **Explicit Table Projectors (`ProjectorRegistry`):**
  - Each table registers a plain Rust projector function `project_row(tx, row_id, cells_map)` (no proc-macros, no `linkme`).
  - Unknown `table_name` or unknown `col_name` cells are stored verbatim in `sync_cells` + `sync_merkle` and silently skipped during projection.
  - Provide `reproject_table(tx, table_name)` and `reproject_all(tx)` for post-upgrade schema migrations.
  - All writes (`put_entity`, `update_fields`, `soft_delete`, `apply_remote_cells`) run inside **one `rusqlite::Transaction`**.
  - Expose high-level CRUD & search operations via a typed `LibraryService` facade in `dsot-core` so CLI, future FFI shells, local IPC, and remote Iroh control adapters share one clean boundary.

### 3.3 Transport-Agnostic Sync Protocol V1 (`crates/core/src/sync/protocol.rs`)

- Define a small async `SyncChannel` trait (`send(SyncMessage)` / `recv() -> SyncMessage`) completely independent of Iroh.
- Wire messages (versioned, self-describing CBOR or serde-named encoding):
  - `Hello { library_id, protocol_version: 1, schema_epoch: 1, device_id, root_hash }`
  - `MerkleReq { prefixes: Vec<String> }` / `MerkleRes { nodes: Vec<(String, [u8; 32])> }`
  - `CellsReq { prefixes: Vec<String>, cursor: Option<String>, limit: u32 }`
  - `CellsBatch { cells: Vec<SyncCell>, has_more: bool }`
  - `Verify { root_hash: [u8; 32] }`
  - `Done`
  - `Error(SyncProtocolError)` (including `LibraryMismatch`, `IncompatibleProtocolVersion`, `IncompatibleSchemaEpoch`, `ClockDriftExceeded`)
- Implement `SyncSession::initiate` and `SyncSession::accept` driving bidirectional reconciliation until both sides report identical `root_hash` → `Done`.

---

## Phase 4: Iroh Peer Transport & Device Pairing (`dsot-core::network`)

**Modules:** `crates/core/src/network/`

- Add `iroh` to workspace dependencies.
- Persistent Ed25519 secret key stored in `<data_dir>/device.key` (permissions `0600` on Unix) so the device's Iroh `EndpointId` and sync `NodeId` are stable across restarts.
- Configure Iroh `Endpoint` relay mode from `config.network.relay_urls` (`RelayMode::Default` when empty, `RelayMode::Custom(...)` when populated).
- `IrohSyncChannel` implementing `SyncChannel` over a bidirectional QUIC stream (`ALPN = b"/dsot/sync/1"`) with length-prefixed frames and bounded max frame size.
- Iroh `Router` handler accepting incoming sync sessions from **paired peers only** (rejecting unknown `EndpointId`s unless explicitly in pairing mode).
- Pairing flow (simple, offline-friendly ticket):
  - Node A runs `dsot device invite` → prints a short pairing ticket containing `(library_id, endpoint_id, relay/addrs, one-time pairing secret)` and listens for pairing.
  - Node B runs `dsot device pair <ticket>` → verifies secret, adopts `library_id` (if empty/uninitialized), registers Node A in `paired_devices`, and triggers initial sync over Iroh.

---

## Phase 5: CLI Library Organization & MusicBrainz Enrichment (`dsot-cli`)

**Modules:** `apps/cli/`

Wire up daily-usable CLI commands over `dsot-core` and `music_brainz`:
- `dsot init` — initialize local `data_dir`, device keypair, `library_id`, and SQLite DB.
- `dsot config init | show | check`
- `dsot artist add | list | show | update | delete | alias-add`
- `dsot release-group add | list | show | delete`
- `dsot release add | list | show | delete`
- `dsot recording add | list | show | delete`
- `dsot track add | list | delete`
- `dsot inbox add | list | resolve | fail | delete`
- `dsot search <query>` — cross-entity FTS5 search.
- `dsot mb search <artist|release-group|release|recording> <query>` & `dsot mb import <entity> <mbid>` — fetch via rate-limited `music_brainz` crate and persist into DSOT (assigning internal `EntityId` + storing `mbid`).
- `dsot device list | invite | pair <ticket> | remove`
- `dsot sync [device]` and `dsot serve` — sync on demand or run as a listening peer/headless home node.

---

## Edge Cases & Schema Evolution Test Matrix

Every item below must be covered by automated tests before Milestone 1 is declared complete:

1. **Per-field config fault isolation:** Invalid value in `log.level` produces 1 warning and uses default `log.level` while keeping custom `data_dir` and `device.name` intact.
2. **Concurrent non-conflicting field edits:** Peer A edits `artist.sort_name`, Peer B edits `artist.mbid` offline → after sync, both fields persist on both peers.
3. **Concurrent conflicting field edits:** Both peers edit `artist.name` offline → both converge deterministically to the higher `(ts_ms, counter, node_id)` HLC.
4. **Concurrent set additions (`artist_aliases`):** Peer A adds alias `"Floyd"` and Peer B adds alias `"The Pink Floyd"` offline → both aliases exist on both peers.
5. **Tombstone non-resurrection:** Peer A soft-deletes an entity (`_deleted = 1`), Peer B reconnects later with older cells → entity remains deleted on both peers.
6. **Clock drift guard:** Remote cell with HLC 1 hour in the future is rejected with `ClockDriftExceeded`.
7. **Mixed-version additive sync & relay (critical):**
   - Peer A (schema v1.1, knows `artists.country` + new table `labels`) writes rows.
   - Peer B (schema v1.0, does NOT know `artists.country` or `labels`) syncs with A → succeeds, reaches identical `root_hash`, stores unknown cells verbatim in `sync_cells`.
   - Peer C (schema v1.1, empty) syncs **only** with Peer B → receives all v1.1 data including `artists.country` and `labels` intact.
   - Peer B upgrades to v1.1 and runs migration + `reproject` → `artists.country` and `labels` materialize from `sync_cells` without re-syncing.
8. **Breaking `schema_epoch` gate:** Peer with `schema_epoch = 2` syncing with `schema_epoch = 1` cleanly fails with `IncompatibleSchemaEpoch { local: 1, remote: 2 }`.
9. **Live two-node Iroh sync:** Two local Iroh endpoints in a Tokio integration test pair, sync edits bidirectionally, and converge to identical SQLite rows and Merkle roots.

---

## Task Breakdown ([work/tasks/m1/index.md](../tasks/m1/index.md))

Tasks live under `work/tasks/m1/` (see [index.md](../tasks/m1/index.md) for implementor instructions, status tracking, and the spec deviations log):

1. `001-device-config.md` — `dsot-core::config` (`bakunin_config` + per-field extraction + warnings) and `dsot config init/show/check`.
2. `002-domain-model-v1.md` — Pure Rust domain types (`Artist`, `ArtistAlias`, `ReleaseGroup`, `Release`, `Recording`, `Track`, `InboxItem`, `PairedDevice`) + validation tests.
3. `003-hlc-and-cell-value.md` — `NodeId`, `Hlc`, `HlcClock` (with drift guard), and canonical `CellValue` binary codec + property/unit tests.
4. `004-sqlite-storage-and-merkle.md` — `rusqlite` (`bundled`) database bootstrap, migrations, `sync_cells`, `sync_merkle` incremental trie, and atomic write primitives.
5. `005-table-projectors-and-fts.md` — Domain tables, selective FTS5 triggers, explicit table projectors, repository CRUD/search APIs, and post-upgrade `reproject` tests.
6. `006-sync-protocol-v1.md` — Transport-agnostic `SyncChannel`, `SyncSession` (Merkle diff + paginated batch exchange + `schema_epoch` gate), and full in-memory multi-peer + mixed-version schema-evolution test suite.
7. `007-iroh-transport-and-pairing.md` — Persistent device key, `IrohSyncChannel`, `Router` handler (`/dsot/sync/1`), pairing ticket handshake, and two-node Iroh integration test.
8. `008-cli-library-and-inbox.md` — `dsot init`, CRUD/search CLI commands for library entities and inbox.
9. `009-cli-musicbrainz-import.md` — `dsot mb search` and `dsot mb import` mapping MusicBrainz entities into DSOT (`EntityId` + `Mbid`).
10. `010-cli-device-sync-and-serve.md` — `dsot device invite/pair/list`, `dsot sync`, and `dsot serve` end-to-end workflow.
