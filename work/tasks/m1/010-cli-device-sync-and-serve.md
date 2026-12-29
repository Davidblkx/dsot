# Task 010: CLI Device Pairing, Sync, and Headless Node (`dsot device`, `dsot sync`, `dsot serve`)

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 5)
- **ADRs:** [ADR 001](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 003](../../../docs/adr/003-runtime-and-node-topology.md)
- **Depends On:** Tasks 007, 008

## Goal

Complete Milestone 1 by exposing device pairing, on-demand synchronization, and headless node hosting in `dsot-cli`, verified with an end-to-end two-CLI-node sync test over Iroh.

## Scope

### Files / Modules to Create or Modify
- `apps/cli/src/commands/device.rs` — `dsot device {info, list, invite, pair <TICKET>, remove <ID>}`.
- `apps/cli/src/commands/sync.rs` — `dsot sync [<DEVICE_ID_OR_NAME>]` (syncs with a specific paired device or all paired devices).
- `apps/cli/src/commands/serve.rs` — `dsot serve` (runs the Iroh `DsotNode` listening for `/dsot/sync/1` and optional pairing until `Ctrl+C` / `SIGTERM`, printing its `EndpointId` and status).
- `apps/cli/src/commands/mod.rs` & `apps/cli/src/main.rs` — wire `device`, `sync`, and `serve`.
- `apps/cli/tests/cli_two_node_sync.rs` — end-to-end test spawning two `dsot` CLI nodes on separate temporary `data_dir`s, pairing them, adding/updating/deleting library items on both sides, syncing, and asserting identical library state!

### Explicit Non-Goals
- Do **not** implement local Unix socket IPC (`dsot.sock`) forwarding yet (deferred to Milestone 2/3 when background daemon + concurrent local CLI usage is added).
- Do **not** implement `iroh-blobs` media transfer or `/dsot/control/1` playback commands (Milestones 2–3).

## Design Requirements

1. **`dsot device`:**
   - `dsot device info`: prints this device's name, `library_id`, `EndpointId`, and `NodeId`.
   - `dsot device list`: lists all active `paired_devices` (name, `EndpointId`, `last_seen`).
   - `dsot device invite [--timeout-secs 300]`: boots `DsotNode`, prints the encoded `PairingTicket`, waits for one peer to pair (and complete initial sync) or exits cleanly on timeout / `Ctrl+C`.
   - `dsot device pair <TICKET>`: boots `DsotNode`, executes the `/dsot/pair/1` handshake, saves the peer, and immediately runs initial metadata sync, printing `SyncStats`.
   - `dsot device remove <ID_OR_NAME>`: soft-deletes (`_deleted = 1`) the peer from `paired_devices` so future incoming syncs from that `EndpointId` are rejected.
2. **`dsot sync [TARGET]`:**
   - Connects to the named/ID'd paired device (or iterates all paired devices if omitted), runs `SyncSession::initiate` over `/dsot/sync/1`, updates `last_seen_ms`, and prints `cells_sent`, `cells_received`, and convergence status.
   - Surfaces `IncompatibleSchemaEpoch` with a clear message telling the user which device needs an upgrade.
3. **`dsot serve`:**
   - Runs as a headless always-on peer (`network.enabled` must be true), listens on `/dsot/sync/1`, logs sync completions cleanly, and shuts down gracefully on `Ctrl+C` (releasing `<data_dir>/dsot.lock` cleanly!).

## Acceptance Criteria & Edge Cases

- [ ] Two separate `dsot` CLI instances on fresh temp `--data-dir`s complete `init` → `device invite` / `device pair` → bidirectional edits → `serve` + `sync` and converge to identical `artist list --json` and `inbox list --json` output.
- [ ] Removing a paired device with `dsot device remove` causes subsequent sync attempts from that peer to be rejected.
- [ ] `dsot serve` shuts down cleanly on signal and releases `dsot.lock` so a subsequent `dsot` CLI command can open `data_dir` immediately.
- [ ] Running `dsot` while `dsot serve` holds `dsot.lock` fails fast with a clear lock error message (no silent corruption).

## Verification

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p dsot-cli -- device --help
cargo run -p dsot-cli -- sync --help
cargo run -p dsot-cli -- serve --help
```
