# Milestone 2 (`m2`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files, Storage Volumes, P2P Transfer, and Cloud Backends](../../plans/002-milestone-2-files.md)
- **Relevant ADRs:**
  - [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 002: Layered, Resilient Device Configuration](../../../docs/adr/002-configuration.md)
  - [ADR 003: Library-First Hybrid Runtime, Node Modes, and Iroh Relays](../../../docs/adr/003-runtime-and-node-topology.md)
  - [ADR 004: Digital Audio Files, Storage Volumes, Health/Priority Resolution, and Pluggable Backends](../../../docs/adr/004-digital-files-and-storage-backends.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m2/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting—an earlier task may have intentionally adjusted a type signature, crate version, or table detail that your task depends on.
3. **Respect task boundaries:** Stick to the files/modules listed in scope and obey the explicit non-goals.
4. **Follow TDD, core invariants, and structural guardrails:**
   - Single-SQLite ACID storage (`rusqlite` `bundled`; no `redb`). Keep `schema_epoch = 1` (all M2 migrations are strictly additive).
   - **Never** sync local filesystem paths (`local_files`), pins (`file_pins`), or cloud credentials (`storage.s3.*`) into `sync_cells`.
   - **Never** modify, move, or delete files inside any `mode = "read_only"` volume.
   - **Never** prune `local_files` for a volume whose `StorageHealth` is `Unavailable`.
   - Offline-testable tests (no live AWS/S3, MusicBrainz, or external Iroh relay calls in `cargo test`).
   - Keep code modular: functions ≤ 80 lines, cognitive complexity ≤ 15, ≤ 6 args, source files ≤ 300 production lines / ≤ 500 total lines, no `.unwrap()`/`.expect()`/`panic!()`/`todo!()` in production code, and no `println!`/`eprintln!` in `dsot-core`. Refactor instead of adding `#[allow(clippy::...)]`.
5. **Verify before finishing:**
   ```bash
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   ```
6. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation from the plan or task spec in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

> Tasks **001** and **002** have no dependencies on each other and can be implemented in parallel.

| Done | Task | Summary | Depends On |
| :---: | --- | --- | --- |
| [x] | [001-dogfood-polish-and-storage-config.md](./001-dogfood-polish-and-storage-config.md) | OS hostname default, quieter `iroh::protocol` logs, default local volume, `[storage.local.*]`, `[storage.s3.*]`, priorities, modes, secret redaction | — |
| [x] | [002-file-domain-model-and-migration.md](./002-file-domain-model-and-migration.md) | `AudioAsset`, `FileLocation`, `LocalFile`, `FilePin`, migration `003_files.sql`, projectors, `LibraryService` file APIs, M1↔M2 sync test | — |
| [x] | [003-offline-audio-scanner.md](./003-offline-audio-scanner.md) | `lofty` + `walkdir` scanner, `StorageHealth` unmounted-volume guard, BLAKE3 streaming hash, offline MBID/ISRC/tag linking, safe pruning | 001, 002 |
| [x] | [004-backend-trait-cache-and-local-volumes.md](./004-backend-trait-cache-and-local-volumes.md) | `StorageHealth`, `FileBackend` trait, `BlobCache` (BLAKE3, pins, LRU), `LocalVolumeBackend` (`.dsot-volume`, `layout`, `remap`), priority `FileFetcher` | 001, 002 |
| [x] | [005-iroh-blobs-p2p-transfer.md](./005-iroh-blobs-p2p-transfer.md) | `iroh-blobs` on `DsotNode`, paired-peer auth, zero-duplication serving across healthy volumes + cache, `IrohPeerBackend`, offline 2-node test | 004 |
| [x] | [006-s3-storage-backend.md](./006-s3-storage-backend.md) | S3-compatible `S3Backend` (`health`, `mode`, `priority`, SigV4, custom endpoint/path-style) + offline mock HTTP server tests | 001, 004 |
| [x] | [007-sync-to-and-copy-management.md](./007-sync-to-and-copy-management.md) | Unified `sync_to_storage`, `upload_asset`, and `remove_copy` for `managed` local volumes & S3 buckets + `read_only` guard tests | 004, 005, 006 |
| [x] | [008-cli-storage-scan-and-cache.md](./008-cli-storage-scan-and-cache.md) | `dsot storage status/remap`, `dsot file scan/list/show/pin/unpin/cache status/prune` + CLI integration tests | 003, 004 |
| [x] | [009-cli-file-transfer-sync-to-and-e2e.md](./009-cli-file-transfer-sync-to-and-e2e.md) | `dsot file fetch/upload/remove-copy/sync-to`, blob serving in `dsot serve`, and offline two-CLI-node E2E test | 007, 008 |

---

## Spec Changes & Deviations Log

Record every intentional deviation from the plan or task specification here so reviewers and downstream implementors stay aligned.

### Entry Template

```markdown
### Task NNN — <Short summary of change>
- **Spec said:** <What the task or plan originally specified>
- **Implemented instead:** <What was actually implemented>
- **Why:** <Concrete technical reason, crate constraint, or edge case discovered>
- **Impact on downstream tasks:** <None, or list affected task numbers and what they should do>
```

---

### Task 001 — Configuration details
- **Spec said:** Secrets are redacted in `config show`; backend names are free; `lofty` and `toml_edit` versions as listed.
- **Implemented instead:** Credentials use a `Secret` type whose `Debug` and JSON output is `***`; this covers `access_key_id` too. Parsing lives in `config/storage/parse.rs`. Volume paths must be absolute. S3 and local names must not clash, and `_cache` and `peers` are reserved. `lofty` 0.26 and `toml_edit` 0.25 are used.
- **Why:** Commands such as `sync-to <STORAGE>` need one namespace. A secret that cannot be formatted cannot leak through logs.
- **Impact on downstream tasks:** 008 and 009 look storages up by name only.

### Task 002 — Extra device-local table
- **Spec said:** `003_files.sql` creates `audio_assets`, `file_locations`, `local_files` and `file_pins`.
- **Implemented instead:** Also `local_volumes(volume_name, volume_id)`, never synced. Projectors gained the column kinds `Blake3` and `U16`; cells with an invalid hash are not materialized.
- **Why:** The marker id must be known even when the old path is gone, or a wrong drive could not be recognized.
- **Impact on downstream tasks:** 003, 004 and 008 use it.

### Task 003 — Scanner
- **Spec said:** `scan_volumes(store, own_endpoint_id, volumes, options)`; only empty `read_only` volumes count as unmounted.
- **Implemented instead:** `scan_volumes(&LocalStorage, volume_names, options)`. Empty volumes are skipped in either mode, and so are managed volumes that lost their marker. `--force-prune` overrides both, but never a missing path or a different `volume_id`. Nothing is pruned if a folder could not be read. Symbolic links inside volumes are not followed. Raw `.aac` files have the codec `Custom("aac_adts")`.
- **Why:** An unmounted managed drive is just as easy to mistake for an empty one.
- **Impact on downstream tasks:** 008 passes volume names. Tagged files without an album create a `Recording` and an `Artist` that are not linked, because the M1 model links them only through releases; `sync-to --artist` does not find such files.

### Task 004 — Storage handles
- **Spec said:** `resolve_local_path`, `prune` and `FileBackend` take the store, endpoint id and volumes as arguments.
- **Implemented instead:** `LocalStorage` bundles them and is the only place that updates the `Peer` location of this device. `FileBackend` methods address copies by `locator` and return boxed futures. Local volumes use `BackendKind::Custom("local")`, which is never synced. Uploads never overwrite: other content at the same path makes the new file name end in ` [<hash>]`. Files changed since the last scan are not deleted. `remap_local_volume` also takes the known `volume_id`. The `default` folder is created only at its built-in location and only if it was never used.
- **Why:** Every path that adds or removes a copy must keep the advertised location correct.
- **Impact on downstream tasks:** 005–009 build on `LocalStorage`.

### Task 005 — `iroh-blobs` with a store of our own
- **Spec said:** Add `iroh-blobs` if compatible; `DsotNode::start` receives the storage configuration.
- **Implemented instead:** `iroh-blobs` 0.105 without its `fs-store`, which would add `redb` and copy every file. `network/blob_store.rs` serves files in place and computes the hash tree on each request, so changed files are never sent. Pairing is checked for every request, not only per connection. `DsotNode::start(&identity, store, &DsotConfig)` replaces the separate arguments. `LazyNode` starts a node only when a peer is needed.
- **Why:** Single-SQLite invariant and zero duplication. Reading a file once more per request is cheap compared to sending it.
- **Impact on downstream tasks:** 009 uses `LazyNode`. Paired devices can also request files from volumes with `advertise_to_peers = false` if they know the hash; the setting only controls what is announced.

### Task 006 — SigV4 implemented directly
- **Spec said:** `hmac`/`sha2` or `object_store`; `s3_sigv4.rs`.
- **Implemented instead:** `hmac` and `sha2` over `reqwest`, in `files/s3/sigv4.rs` and `files/s3/request.rs`, checked against the signature example in the AWS documentation. Uploads are a single `PUT`, which S3 limits to 5 GB. A 403 on the bucket counts as available.
- **Why:** Small dependency tree. Keys restricted to objects may not inspect the bucket.
- **Impact on downstream tasks:** None. Only a mock server was used; no real provider has been tested.

### Task 007 — `sync-to --delete` keeps last copies
- **Spec said:** Delete every copy outside the selection.
- **Implemented instead:** A copy is kept, and counted in `kept_last_copies`, if no other copy is known on an available volume, on another device or in the cloud. The cache does not count. Copies of assets deleted from the library are always removed. Only indexed files are ever deleted.
- **Why:** A mirror command must not destroy the only copy of a recording.
- **Impact on downstream tasks:** 009 reports the number.

### Tasks 008 and 009 — CLI details
- **Spec said:** `sync-to` with a selector; `fetch` by priority.
- **Implemented instead:** `--all` is the default selection. `--peer` and `--backend` ask that source even if it never announced the asset. A failed `pin` leaves no pin; `--no-fetch` pins anyway. `storage remap` needs the library lock, so `dsot serve` must be stopped first.
- **Why:** Mistyped artist and release ids fail instead of selecting nothing, which would be dangerous with `--delete`.
- **Impact on downstream tasks:** None.
