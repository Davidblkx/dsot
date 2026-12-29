# Task 007: Iroh Peer Transport, Relay Config, and Device Pairing (`dsot-core::network`)

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 4)
- **ADRs:** [ADR 001](../../../docs/adr/001-sync-and-schema-evolution.md), [ADR 002](../../../docs/adr/002-configuration.md), [ADR 003](../../../docs/adr/003-runtime-and-node-topology.md)
- **Depends On:** Tasks 001, 006

## Goal

Implement the Iroh peer-first network layer in `crates/core/src/network/`: persistent Ed25519 device identity, configurable `RelayMode` (`network.relay_urls`), framed `IrohSyncChannel` implementing `SyncChannel` on ALPN `b"/dsot/sync/1"`, paired-peer authorization, and a ticket-based device pairing handshake (`b"/dsot/pair/1"`).

## Scope

### Files / Modules to Create or Modify
- `Cargo.toml` — add `iroh = "1"` (matching compatible version) and `serde_json` / `rmp-serde` (use named serialization or JSON for framed protocol messages) to `[workspace.dependencies]`.
- `crates/core/Cargo.toml` — add `iroh`, `tokio`, `serde_json`.
- `crates/core/src/error.rs` — add network/pairing error variants (`Network`, `UnauthorizedPeer`, `InvalidPairingTicket`, `PairingRejected`, `FrameTooLarge`).
- `crates/core/src/network/mod.rs` — `DsotNode` (wraps Iroh `Endpoint`, `Router`, persistent keypair, and `Arc<Mutex<DsotStore>>` or actor handle).
- `crates/core/src/network/identity.rs` — load or generate persistent Ed25519 secret key at `<data_dir>/device.key` (chmod `0600` on Unix) and derive `NodeId` from its public key (`EndpointId`).
- `crates/core/src/network/framing.rs` — length-prefixed (`u32` BE + payload, bounded `MAX_FRAME_BYTES`, e.g., 16 MiB) async `send_frame` / `recv_frame` over Iroh `SendStream` / `RecvStream` using self-describing JSON (or named CBOR) encoding.
- `crates/core/src/network/sync_transport.rs` — `IrohSyncChannel` implementing `SyncChannel`, plus `SyncProtocolHandler` (`iroh::protocol::ProtocolHandler`) on ALPN `b"/dsot/sync/1"` enforcing that incoming `remote_endpoint_id` is in `paired_devices` (and not deleted).
- `crates/core/src/network/pairing.rs` — `PairingTicket` (base64/string-encoded `{ library_id, endpoint_id, relay_url, direct_addrs, secret }`), `PairProtocolHandler` on ALPN `b"/dsot/pair/1"` accepting a one-time pairing session, verifying the secret, adding the joining peer to `paired_devices`, and returning host device info.
- `crates/core/tests/iroh_sync.rs` — live two-node local Iroh integration test.

### Explicit Non-Goals
- Do **not** implement `iroh-blobs` media transfer yet (Milestone 2).
- Do **not** implement `/dsot/control/1` remote playback commands yet (Milestone 3).
- Do **not** build multi-user token/server auth machinery.

## Design Requirements

1. **Persistent Device Identity:**
   - Stored in `<data_dir>/device.key`.
   - `NodeId` for `HlcClock` is deterministically derived from `endpoint_id.as_bytes()` via `NodeId::from_bytes_hashed`.
2. **Relay Configuration (ADR 003):**
   - If `config.network.relay_urls` is empty → `iroh::RelayMode::Default`.
   - If non-empty → parse URLs into `iroh::RelayMap` and use `iroh::RelayMode::Custom(map)`.
   - Tests may also configure `RelayMode::Disabled` (direct localhost addresses) so integration tests run fast and **100% offline** with zero external relay dependency!
3. **Authorization on `/dsot/sync/1`:**
   - Extract authenticated `remote_id = conn.remote_id()` from the QUIC/TLS handshake.
   - Check `paired_devices` in `DsotStore` for a non-deleted entry matching `remote_id`.
   - Reject unknown or removed peers immediately before running `SyncSession::accept`.
4. **One-Time Pairing Flow (`/dsot/pair/1`):**
   - Inviter generates a random 32-byte one-time `secret`, activates a temporary pairing window (single-use or explicit cancel), and prints `PairingTicket::encode()`.
   - Joiner decodes `PairingTicket`, connects over `/dsot/pair/1`, sends `{ secret, device_name }`.
   - Inviter verifies `secret` (constant-time comparison), records joiner's `EndpointId` + `device_name` in `paired_devices`, invalidates the one-time secret, and responds `{ accepted: true, library_id, host_name }`.
   - Joiner verifies its local `library_id` (adopting `library_id` if freshly initialized/empty, or erroring if bound to a different non-empty library), records inviter in `paired_devices`, and can immediately invoke `sync_with(inviter_endpoint_id)`.

## Acceptance Criteria & Edge Cases

- [ ] `<data_dir>/device.key` persists across restarts and produces the exact same `EndpointId` and `NodeId`.
- [ ] Unpaired peer attempting `/dsot/sync/1` is rejected with `UnauthorizedPeer`.
- [ ] Pairing with a wrong secret is rejected and does not register the peer.
- [ ] Reusing a pairing ticket after it succeeded is rejected.
- [ ] **Offline two-node Iroh integration test** (`RelayMode::Disabled`, direct local addrs): Node A creates an artist & inbox item, issues a pairing ticket, Node B pairs with Node A and runs bidirectional sync over Iroh, Node B creates a release & edits the artist, syncs again → both nodes converge to identical SQLite rows and Merkle `root_hash`.

## Verification

```bash
cargo test -p dsot-core --test iroh_sync
cargo clippy --workspace --all-targets -- -D warnings
```
