# Task 009: CLI File Fetch, Upload, `sync-to`, Blob Serving, and Two-Node E2E Test

- **Milestone Index:** [m2/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 002: Milestone 2 — Digital Files](../../plans/002-milestone-2-files.md) (Phase 7 & Verification Matrix)
- **ADRs:** [ADR 003](../../../docs/adr/003-runtime-and-node-topology.md), [ADR 004](../../../docs/adr/004-digital-files-and-storage-backends.md)
- **Depends On:** Tasks 007, 008

## Goal

Complete Milestone 2 by wiring `dsot file fetch`, `dsot file upload`, `dsot file remove-copy`, `dsot file sync-to`, and auto-fetch on `dsot file pin`, ensuring `dsot serve` serves blobs to paired peers, and proving the entire pipeline end-to-end with an offline two-CLI-node integration test.

## Scope

### Files / Modules to Create or Modify
- `apps/cli/src/commands/file/transfer.rs` — implement:
  - `dsot file fetch <ASSET_ID> [--peer <DEVICE>] [--addr <IP:PORT>] [--backend <NAME>]`
  - `dsot file upload <ASSET_ID> --to <STORAGE>`
  - `dsot file remove-copy <ASSET_ID> --from <STORAGE>`
  - `dsot file sync-to <STORAGE> [--pinned | --artist <ID> | --release <ID> | --all] [--delete] [--peer <DEVICE>] [--addr <IP:PORT>]`
- `apps/cli/src/commands/file/cache.rs` — update `dsot file pin <ASSET_ID> [--peer <DEVICE>] [--addr <IP:PORT>] [--backend <NAME>] [--no-fetch]` so pinning a non-local asset fetches it into `BlobCache` first (unless `--no-fetch`).
- `apps/cli/src/commands/file/mod.rs` — register `fetch`, `upload`, `remove-copy`, and `sync-to`.
- `apps/cli/src/commands/serve.rs` — ensure `dsot serve` passes `config.storage` into `DsotNode::start` so healthy local volumes + cache are served over Iroh to paired peers.
- `apps/cli/tests/cli_two_node_files.rs` — 100% offline two-CLI-node E2E test (`relay_enabled = false`):
  1. Node A initializes with a temp local volume containing a generated tagged audio file, runs `dsot file scan`, and starts `dsot serve --invite`.
  2. Node B pairs with Node A (receiving synced `AudioAsset` + `FileLocation(Peer)` metadata).
  3. Node B runs `dsot file pin <ASSET_ID> --peer <A> --addr <A_ADDR>` (fetching the file over Iroh into Node B's `BlobCache` and pinning it).
  4. Verify Node B's cached file matches Node A's original file byte-for-byte, `dsot file cache prune --max-bytes 0` preserves the pinned copy, and `dsot file sync-to <managed_player_vol> --pinned` writes an organized copy onto a second `managed` volume (simulating an MP3 player)!

### Explicit Non-Goals
- Do **not** implement audio playback, transcoding, or Google Drive OAuth (Milestone 3 / follow-up).

## Design Requirements

1. **Priority Resolution & Overrides:**
   - Default `dsot file fetch` resolves across all healthy local volumes, cache, paired peers, and configured S3 backends in ascending `priority` order.
   - `--peer` / `--addr` narrows peer fetch (and supplies direct address in LAN/offline mode); `--backend` narrows to a specific configured S3 backend.
2. **`sync-to` Defaults & Safety:**
   - `dsot file sync-to` accepts any configured `managed` local volume name (including `"default"`) or `managed` S3 backend name, refusing `read_only` storages clearly.
3. **Clean Lock Release:**
   - Every network-using `dsot file` command shuts down its temporary `DsotNode` cleanly so `dsot.lock` is always released.

## Acceptance Criteria & Edge Cases

- [ ] Two-CLI-node E2E test (`cli_two_node_files.rs`) passes 100% offline (`relay_enabled = false`), proving `scan → sync → fetch/pin over Iroh → cache prune protection → sync-to managed volume`.
- [ ] `dsot file fetch` on an already-local asset succeeds immediately without opening an Iroh endpoint.
- [ ] `dsot file upload` / `sync-to` / `remove-copy` targeting a `read_only` volume or unknown storage name fails with a clear, actionable error.

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- file --help
```
