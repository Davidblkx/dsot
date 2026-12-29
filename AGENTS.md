# AGENTS.md

Instructions for AI coding agents working on DSOT (`next_gen`). Read [README.md](./README.md) first—it defines the project's North Star, principles, and milestone priorities.

## Core Invariants (Do Not Violate)

1. **Single-SQLite ACID storage:** Domain data, FTS5 search indexes, and the sync operation log live in one SQLite database. Do not introduce a second embedded database (e.g., `redb`) that creates dual-write hazards.
2. **Schema-evolvable sync:** Sync operations must be versioned and self-describing (e.g., named fields / explicit schema version) so older journal entries survive struct and table evolution. Keep sync logic decoupled from network transport.
3. **Internal IDs vs. external anchors:** Always use `dsot_core::model::EntityId` (UUIDv7) as internal primary keys. Store `Mbid` and other external IDs as optional fields—never require an MBID to create or sync a local entity.
4. **Peer-first networking:** Use Iroh for device-to-device transport and `iroh-blobs` for content-addressed media transfer. Do not build a mandatory central server.
5. **Single-owner, multi-device first:** Avoid premature multi-user auth/token machinery while keeping storage boundaries clean for future expansion.
6. **UI-agnostic core:** `crates/core/` (`dsot-core`) must never depend on CLI or GUI crates. Keep public APIs clean and FFI-friendly for future native shells (including Android Auto).
7. **Simplicity over macro/crate sprawl:** Keep core domain/storage/sync/network modules inside `crates/core/` unless a crate is genuinely standalone (like `crates/music_brainz`). Avoid opaque procedural macros that force dummy tables or hide SQL behavior.

## Workspace Layout

- `crates/core/` (`dsot-core`) — Core domain model, SQLite storage, sync engine, Iroh networking, and file/backend abstractions.
- `crates/music_brainz/` (`music_brainz`) — Standalone, rate-limited MusicBrainz API client (and future genuinely standalone library crates live under `crates/`).
- `apps/cli/` (`dsot-cli`, binary `dsot`) — Primary client interface for testing and daily usage (future client apps live under `apps/`).
- `docs/` — ADRs (`docs/adr/`) and C4 architecture docs (`docs/architecture/`). Update docs when making consequential architectural changes; never document planned features as already implemented.
- `work/` — Structured planning pipeline:
  - `work/thoughts/` — Unstructured ideas and explorations.
  - `work/plans/` — Complete feature designs (goals, data/sync/schema impact, edge cases, verification).
  - `work/tasks/` — Small, self-contained tasks derived from plans, written clearly enough for smaller models to implement with minimal ambiguity.

## Planning & Task Workflow (`work/`)

Follow this gated loop for every milestone or major feature—do **not** skip ahead:

1. **Discuss objectives:** Align on milestone goals and non-goals against [README.md](./README.md).
2. **Drill on questions:** Challenge assumptions and resolve architectural trade-offs, edge cases, and open forks.
3. **Write ADRs & Plan:** Draft any needed ADRs in `docs/adr/` and the full feature design in `work/plans/`.
4. **Stop for review:** Present the ADRs and plan to the user and **wait for explicit approval** before generating tasks.
5. **Write tasks:** Only after the plan is approved, split it into small, self-contained tasks under `work/tasks/<milestone>/` with an `index.md` (implementor instructions, dependency checklist, and a Spec Changes & Deviations Log).

When breaking an approved plan into tasks (`work/tasks/`), each task file should include:
- Link to the milestone `index.md` and parent plan in `work/plans/`
- Exact files/modules in scope (and explicit non-goals)
- Concrete acceptance criteria and edge cases
- Exact verification commands (`cargo test ...`, CLI invocations)

## Engineering Standards

- **Test-Driven Development:** Every feature, bug fix, and sync/schema invariant must have automated tests (unit and/or integration). Network-dependent code must be testable offline via traits or local fixtures.
- **MusicBrainz etiquette:** All HTTP requests in `music_brainz` must go through its shared rate-limited HTTP client (max 1 req/sec) with a configured `User-Agent`.
- **Error handling:** Use `thiserror` in library crates (`dsot-core`, `music_brainz`) and `anyhow` in binary apps (`dsot-cli`). Do not use `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, or `dbg!()` in production code (enforced by workspace Clippy lints; allowed in tests). Do not use `println!`/`eprintln!` inside `dsot-core`.
- **Modularity & file/function size guardrails:** Enforced automatically by `clippy.toml` and `crates/core/tests/code_hygiene.rs`:
  - Max **80 lines** per function (`clippy::too_many_lines`), cognitive complexity ≤ **15**, max **6** arguments.
  - Max **300 non-test lines** (and **500 total lines**) per `.rs` file under `crates/*/src` and `apps/*/src`. Split responsibilities into focused submodules instead of growing large files or bypassing lints with `#[allow(...)]`.
- **Verification before finishing:** Run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` and ensure both pass cleanly with zero warnings.
- **Git hygiene:** Never commit or push unless the user explicitly asks you to.
