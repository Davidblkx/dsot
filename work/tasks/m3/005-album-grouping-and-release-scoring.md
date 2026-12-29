# Task 005: Album Grouping & Provider-Agnostic Release Scoring (`crates/core/src/files/importer/`)

- **Milestone Index:** [m3/index.md](./index.md) *(read implementor instructions & log any spec deviations)*
- **Parent Plan:** [Plan 003: Milestone 3 — Local File Management](../../plans/003-milestone-3-local-file-management.md) (Phases 4.1–4.2)
- **ADRs:** [ADR 005](../../../docs/adr/005-local-file-import-organization-and-tagging.md)
- **Depends On:** Task 004

## Goal

Implement the first two stages of the automatic album importer under `crates/core/src/files/importer/`:
1. `group.rs` — walk a directory, probe audio files, group into `AlbumGroup` candidates (embedded `album` tag → parent folder fallback, merging `Disc N` / `CD N` sibling subfolders), and sort tracks cleanly.
2. `score.rs` — match each `AlbumGroup` against any `CatalogProvider` (zero `music_brainz` imports!) using exact embedded release MBID lookup or weighted confidence scoring on track count, album title, artist, and track order/title/duration alignment.

## Scope

### Files / Modules to Create or Modify
- `crates/core/src/files/importer/mod.rs` — export grouping and scoring types.
- `crates/core/src/files/importer/group.rs` — `ProbedFile`, `AlbumGroup` (`source_dir`, `album_hint`, `artist_hint`, `release_mbid_hint`, `tracks: Vec<ProbedFile>`), `GroupingReport` (`groups`, `errors`), and `group_directory(root: &Path)`.
- `crates/core/src/files/importer/score.rs` — `MatchDecision` (`Matched { release, score, track_map }`, `Ambiguous { candidates }`, `Unmatched { best }`, `ProviderError(String)`), `ScoredCandidate`, `DEFAULT_MIN_CONFIDENCE = 0.85`, `MIN_RUNNER_UP_MARGIN = 0.05`, `score_release(group, candidate)`, and `match_album_group(group, provider, min_confidence)`.
- `crates/core/src/files/mod.rs` — declare `pub mod importer;`.
- `crates/core/tests/file_importer_match.rs` — thorough offline unit & fixture tests covering grouping edge cases and release scoring.

### Explicit Non-Goals
- Do **not** import `music_brainz` types in `crates/core/src/files/importer/` (use `crate::catalog::*` only!).
- Do **not** copy/move files, write tags, or write to SQLite/Inbox yet (Task 006).

## Design Requirements

1. **Album Grouping (`group.rs`):**
   - Walk `root` recursively (skipping hidden files and not following symlinks), probing supported audio extensions via `AudioProbe::read` (per-file read/corrupt errors go into `GroupingReport::errors`, never aborting valid files).
   - Grouping priority:
     1. If a file has a non-empty `album` tag: group by normalized `(album_artist.or(artist), album)`.
     2. Otherwise (missing `album` tag): group by parent directory path. If sibling subdirectories match `^((cd|disc|disk)\s*0*(\d+))$` (case-insensitive) under a common parent, merge them into a single `AlbumGroup` rooted at the parent folder and infer `disc_number = N` when the tag lacks one.
   - Determine `album_hint` (most common non-empty album tag, else folder name), `artist_hint` (most common non-empty album_artist/artist tag), and `release_mbid_hint` (if all files that have a `mb_release_id` agree on the same MBID).
   - Sort `tracks` within each group by `(disc_number.unwrap_or(1), track_number.unwrap_or(u32::MAX), filename)`.
2. **Release Scoring (`score.rs`):**
   - Text normalization: lowercase, strip diacritics/punctuation, collapse whitespace.
   - Similarity function: normalized Levenshtein similarity in `[0.0, 1.0]` (small pure-Rust helper, no extra crate needed).
   - Weighted score in `[0.0, 1.0]`:
     - **Track count** (`0.30`): `1.0` if exact match, `0.3` if `abs_diff == 1`, `0.0` otherwise.
     - **Album title** (`0.25`): normalized similarity between `group.album_hint` and `release.title`.
     - **Artist** (`0.15`): normalized similarity between `group.artist_hint` and `release.artist.name` (`0.5` neutral if `artist_hint` is missing).
     - **Track order & title/duration alignment** (`0.30`): align `group.tracks` against `release.tracks` (sorted by `(disc_number, position)`). For each aligned pair, average normalized title similarity (when file has a title) and duration closeness (`1.0` if within ±3s, linearly decaying to `0.0` at ±15s; neutral if duration unavailable).
   - Decision rules:
     - If `release_mbid_hint` is `Some(mbid)` and `provider.lookup_release` succeeds with matching track count → `Matched { score: 1.0, .. }`.
     - Otherwise query `provider.search_releases` (top 5), look up full tracklists for candidates, score all, sort descending:
       - If best `< min_confidence` → `Unmatched`.
       - If runner-up exists and `(best.score - second.score) < MIN_RUNNER_UP_MARGIN` → `Ambiguous`.
       - Otherwise → `Matched`.
     - Provider HTTP/rate-limit errors return `MatchDecision::ProviderError(msg)` so the pipeline can route cleanly to `InboxItem` instead of crashing the whole batch.

## Acceptance Criteria & Edge Cases

- [ ] Flat directory containing tracks from 2 different albums splits cleanly into 2 `AlbumGroup`s by album tag.
- [ ] Folder with untagged WAV files falls back to folder grouping; `Disc 1` + `Disc 2` subfolders merge into 1 multi-disc `AlbumGroup`.
- [ ] Exact track count + matching album/artist/track order scores ≥ 0.85 and returns `MatchDecision::Matched`.
- [ ] Candidate with wrong track count (e.g., 10 vs 12 tracks) or two near-tied candidates returns `Unmatched` or `Ambiguous` rather than guessing.
- [ ] Provider error (e.g., simulated 509 exhaustion) returns `MatchDecision::ProviderError`.

## Verification

```bash
cargo test -p dsot-core --test file_importer_match
cargo clippy --workspace --all-targets -- -D warnings
```
