# Task 003: CLI, HTTP API, Desktop (Tauri) & UniFFI Wiring for M16

- **Index:** [work/tasks/m16/index.md](./index.md)
- **Parent Plan:** [Plan 016](../../plans/016-milestone-16-album-first-library-model.md)
- **ADR:** [ADR 009: Album-First Library Model, Virtual Editions, and Composers](../../../docs/adr/009-album-first-library-model.md)
- **Depends On:** [Task 001](./001-schema-models-and-crdt-sync.md), [Task 002](./002-album-discography-composers-and-virtual-editions-core.md)

## Scope

### In Scope
1. **CLI (`apps/cli/src/commands/`):**
   - `dsot composer list|add|show|delete` (supports `--json`).
   - `dsot album list`, `dsot album set-year <ALBUM_ID> <YEAR>`, `dsot album set-default <ALBUM_ID> <RELEASE_ID>` (or `--clear`), `dsot album set-composers <ALBUM_ID> <COMPOSER_ID>...`.
   - `dsot release create-edition <SOURCE_RELEASE_ID> --from <PROVIDER:EXTERNAL_ID> [--set-default]` (uses `preview_virtual_edition` + `create_virtual_edition`, prints match summary, supports `--json`).
2. **HTTP API (`apps/cli/src/http/`):**
   - All new routes behind `require_login` (add every new route to `apps/cli/src/http/tests/auth.rs`!):
     - `GET /api/v1/albums` → `Vec<AlbumSummary>`
     - `PATCH /api/v1/release-groups/{id}` (`ReleaseGroupPatch`) → `ReleaseGroup`
     - `PUT /api/v1/release-groups/{id}/composers` (`{ composer_ids }`) → `Vec<Composer>`
     - `POST /api/v1/release-groups/{id}/contributors` (`{ artist_id }`) & `DELETE /api/v1/release-groups/{id}/contributors/{artist_id}`
     - `GET /api/v1/composers`, `POST /api/v1/composers`, `GET /api/v1/composers/{id}`, `PATCH /api/v1/composers/{id}`, `DELETE /api/v1/composers/{id}`
     - `GET /api/v1/releases/{id}/edition-candidates` → `EditionCandidatesReport`
     - `POST /api/v1/releases/{id}/virtual-edition/preview` (`{ provider, external_id }`) → `VirtualEditionPreview`
     - `POST /api/v1/releases/{id}/virtual-edition` (`CreateVirtualEditionRequest`) → `ReleaseDetails`
   - Ensure `GET /api/v1/artists/{id}` includes grouped discography (and `GET /api/v1/releases/{id}` includes `derived_from_release_id`, `country`, and sibling editions / default status for the Editions switcher!).
3. **Desktop Tauri Commands (`apps/desktop/src-tauri/src/`):**
   - Expose all new `App` methods (`list_albums`, `update_release_group`, `set_album_composers`, `add_album_contributor`, `remove_album_contributor`, `list_composers`, `get_composer`, `create_composer`, `update_composer`, `delete_composer`, `edition_candidates`, `preview_virtual_edition`, `create_virtual_edition`) and register them in `lib.rs`.
4. **UniFFI Bindings (`crates/ffi/src/`):**
   - Mirror all new records (`FfiAlbumSummary`, `FfiComposer`, `FfiComposerSummary`, `FfiComposerDetails`, `FfiEditionCandidatesReport`, `FfiVirtualEditionPreview`, `FfiCreateVirtualEditionRequest`, updated `ArtistDetails`, `ReleaseDetails`, `SearchResults`) and `DsotApp` methods.
   - Keep `crates/ffi` free of desktop audio deps!

### Non-Goals
- Web/Desktop Svelte UI changes (Tasks 004 & 005).
- Android Kotlin UI changes (Task 006).

## Acceptance Criteria & Edge Cases
- HTTP auth test verifies `401` for every new endpoint without login.
- CLI, HTTP, Desktop (`apps/desktop/src-tauri/tests/commands.rs`), and FFI (`crates/ffi/tests/`) offline tests cover Album listing/default/year, Composer CRUD & linking, Artist discography sections, and Virtual Edition preview/creation.
- `cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings` passes cleanly.

## Verification Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p dsot-cli --no-default-features --all-targets -- -D warnings
cargo test --workspace
cargo clippy --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```
