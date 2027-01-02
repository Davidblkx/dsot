# Milestone 19 (`m19`) — Task Index & Implementation Log

- **Parent Plan:** [Plan 019: Milestone 19 — Album, Edition & Artist Artwork Backend](../../plans/019-milestone-19-artwork-backend.md)
- **Relevant ADRs:**
  - [ADR 001: Sync and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
  - [ADR 004: Digital Audio Files and Storage Backends](../../../docs/adr/004-digital-files-and-storage-backends.md)
  - [ADR 006: Multi-Provider Catalog and External IDs](../../../docs/adr/006-multi-provider-catalog-and-external-ids.md)
  - [ADR 009: Album-First Library Model](../../../docs/adr/009-album-first-library-model.md)
  - [ADR 011: Content-Addressed Artwork Storage, P2P Sync, and Multi-Provider Acquisition](../../../docs/adr/011-artwork-storage-sync-and-providers.md)

---

## Instructions for Implementors

Before writing code for any task in `work/tasks/m19/`:

1. **Read context first:** Review [README.md](../../../README.md), [AGENTS.md](../../../AGENTS.md), [ADR 011](../../../docs/adr/011-artwork-storage-sync-and-providers.md), [Plan 019](../../plans/019-milestone-19-artwork-backend.md), and your specific task file.
2. **Check the Spec Changes & Deviations Log below** *before* starting.
3. **Respect core safety & hygiene invariants:**
   - **Additive schema evolution only:** `009_artwork.sql` keeps `schema_epoch = 1`; use **deterministic UUIDv5 `EntityId` per `(entity_kind, entity_id)`** so concurrent offline fetches target the exact same `row_id` and converge cleanly via LWW HLC.
   - **No binary blobs in SQLite:** Only lightweight metadata (`blake3`, `mime_type`, `width`, `height`, `byte_size`, `source`, `updated_at_ms`) goes into `artworks` / `sync_cells`. Image bytes live strictly in `<data_dir>/covers/<aa>/<blake3>`.
   - **Pure-Rust image pipeline:** Use `image = { version = "0.25", default-features = false, features = ["jpeg", "png", "webp"] }` (no C `libwebp` encoding deps). Normalize to **JPEG quality 85, max 600×600** (never upscaling, preserving aspect ratio, compositing alpha over white), enforcing safety limits (≤ 25 MiB raw input, ≤ 10,000×10,000 px).
   - **Offline-testable providers:** All HTTP clients (Deezer, Cover Art Archive, Discogs) must support configurable `base_url` for 100% offline mock-HTTP tests. Never let an artwork download failure abort a file scan or album import.
   - **Audio feature gating:** Keep `crates/ffi` and `dsot-cli --no-default-features` free of desktop audio deps.
   - **Code hygiene limits:** ≤ 300 non-test lines / ≤ 500 total lines per `.rs` file under `crates/*/src` and `apps/*/src`, ≤ 80 lines per function, cognitive complexity ≤ 15, ≤ 6 args, zero `.unwrap()`/`.expect()`/`panic!()` in prod code.
4. **Verify before finishing:**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings
   cargo test --workspace
   ```
5. **Update this index when done:**
   - Mark your task's status in the table below (`[ ]` → `[x]`).
   - Log any intentional deviation in the **Spec Changes & Deviations Log** below.
   - Do **not** commit or push unless the user explicitly asks you to.

---

## Task Checklist & Dependency Order

| Done | Task | Summary | Depends On |
| :---: | --- | --- | :---: |
| [ ] | [001-artwork-schema-model-and-cover-store.md](./001-artwork-schema-model-and-cover-store.md) | `image` dep, migration `009_artwork.sql`, deterministic UUIDv5 `Artwork` CRDT entity, album cover resolution, pure-Rust JPEG normalizer (max 600×600 q85), `<data_dir>/covers/` `CoverStore` | — |
| [ ] | [002-p2p-artwork-sync-and-s3-fallback.md](./002-p2p-artwork-sync-and-s3-fallback.md) | `iroh-blobs` `blob_store` integration for `CoverStore`, eager P2P cover pull in `AutoSync` & `sync_network`, optional S3 cover mirror/fallback, orphan pruning, 2-node Iroh sync tests | 001 |
| [ ] | [003-local-extraction-and-online-providers.md](./003-local-extraction-and-online-providers.md) | Local sidecar + on-demand `lofty` embedded extraction, Deezer album/artist images, Cover Art Archive client, Discogs release/artist images, candidate discovery, scan/import/virtual-edition hooks | 001 |
| [ ] | [004-app-cli-http-and-ffi-artwork-api.md](./004-app-cli-http-and-ffi-artwork-api.md) | `App` artwork facade, `dsot artwork` CLI commands, `/api/v1/artwork/...` HTTP endpoints (immutable `ETag`), `cover_blake3` on album/release/artist DTOs, `dsot-ffi` UniFFI bindings | 002, 003 |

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
