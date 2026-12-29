# Task 002: Domain Model v1 (`dsot-core::model`)

- **Milestone Index:** [m1/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 001: Milestone 1 Foundation](../../plans/001-milestone-1-foundation.md) (Phase 2)
- **ADRs:** [ADR 001: Single-SQLite Storage, Cell-Level LWW Sync, and Schema Evolution](../../../docs/adr/001-sync-and-schema-evolution.md)
- **Depends On:** None (can run in parallel with Task 001)

## Goal

Define the pure-Rust Milestone 1 domain entities in `crates/core/src/model/` with internal `EntityId` (UUIDv7) primary keys, optional `Mbid` external anchors, and LWW-friendly structures (no multi-valued JSON arrays or opaque msgpack payloads).

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/model/mod.rs` — keep `EntityId` and `Mbid`, re-export all entity modules.
- `crates/core/src/model/artist.rs` — `Artist`, `ArtistAlias`.
- `crates/core/src/model/release_group.rs` — `ReleaseGroup`, `ReleaseGroupType`.
- `crates/core/src/model/release.rs` — `Release`.
- `crates/core/src/model/recording.rs` — `Recording`.
- `crates/core/src/model/track.rs` — `Track`.
- `crates/core/src/model/inbox.rs` — `InboxItem`, `InboxKind`, `InboxStatus`.
- `crates/core/src/model/device.rs` — `PairedDevice`.

### Explicit Non-Goals
- Do **not** add SQLite (`rusqlite`) or sync/macro derives to model structs; keep `model` pure Rust (`serde` + std + `uuid`).
- Do **not** add `AudioAsset`, `FileLocation`, `Playlist`, `PhysicalItem`, or concert/event entities (Milestones 2–4).

## Design Requirements

Every entity has `pub id: EntityId` and `pub deleted: bool` (default `false`), and uses soft references (`EntityId`) to related entities:

1. **`Artist`**:
   - `id: EntityId`, `mbid: Option<Mbid>`, `name: String`, `sort_name: Option<String>`, `disambiguation: Option<String>`, `deleted: bool`.
2. **`ArtistAlias`** (separate child entity per ADR 001 so concurrent alias additions merge):
   - `id: EntityId`, `artist_id: EntityId`, `name: String`, `deleted: bool`.
3. **`ReleaseGroup` & `ReleaseGroupType`**:
   - `ReleaseGroupType`: `Album`, `Single`, `Ep`, `Broadcast`, `Live`, `Other`, `Unknown` (`#[default]`), `Custom(String)`.
   - Must round-trip through `as_str(&self) -> &str` and `from_str_lossless(s: &str) -> Self` (unknown strings become `Custom(s)`, never failing deserialization for forward compatibility!).
   - `ReleaseGroup`: `id: EntityId`, `mbid: Option<Mbid>`, `artist_id: EntityId`, `title: String`, `primary_type: ReleaseGroupType`, `deleted: bool`.
4. **`Release`**:
   - `id: EntityId`, `mbid: Option<Mbid>`, `release_group_id: EntityId`, `title: String`, `barcode: Option<String>`, `release_date: Option<String>` (partial ISO date: `YYYY`, `YYYY-MM`, or `YYYY-MM-DD`), `format: Option<String>`, `label: Option<String>`, `deleted: bool`.
5. **`Recording`**:
   - `id: EntityId`, `mbid: Option<Mbid>`, `title: String`, `duration_ms: Option<u64>`, `isrc: Option<String>`, `deleted: bool`.
6. **`Track`**:
   - `id: EntityId`, `mbid: Option<Mbid>`, `release_id: EntityId`, `recording_id: EntityId`, `disc_number: u32`, `position: u32`, `title: String`, `deleted: bool`.
7. **`InboxItem`, `InboxKind`, `InboxStatus`**:
   - `InboxKind`: `Artist`, `Release`, `Track`, `Link`, `File`, `Note`, `Custom(String)` (lossless `as_str` / `from_str_lossless`).
   - `InboxStatus`: `Pending` (`#[default]`), `Resolved`, `Failed`, `Custom(String)` (lossless `as_str` / `from_str_lossless`).
   - `InboxItem`: `id: EntityId`, `kind: InboxKind`, `content: String`, `status: InboxStatus`, `resolved_id: Option<EntityId>`, `deleted: bool`.
   - Helper methods: `InboxItem::new(kind, content)`, `resolve(&mut self, target_id: EntityId)`, `mark_failed(&mut self)`, `reopen(&mut self)`.
8. **`PairedDevice`**:
   - `id: EntityId`, `endpoint_id: String`, `name: String`, `last_seen_ms: Option<i64>`, `deleted: bool`.

## Acceptance Criteria & Edge Cases

- [ ] All entities construct cleanly with `EntityId::new()` and optional `Mbid` (`None` by default).
- [ ] `ReleaseGroupType`, `InboxKind`, and `InboxStatus` round-trip all known variants and preserve unknown strings via `Custom(String)` without erroring.
- [ ] `InboxItem::resolve`, `mark_failed`, and `reopen` update `status` and `resolved_id` consistently (`mark_failed` and `reopen` clear `resolved_id`).
- [ ] All entities implement `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`.
- [ ] Unit tests cover every enum round-trip, unknown-variant preservation, and `InboxItem` state transitions.

## Verification

```bash
cargo test -p dsot-core
cargo clippy --workspace --all-targets -- -D warnings
```
