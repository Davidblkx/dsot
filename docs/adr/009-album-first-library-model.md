# ADR 009: Album-First Library Model, Virtual Editions, and Composers

- **Status:** Accepted
- **Date:** 2027-01-01
- **Deciders:** David Pires

## Context

DSOT's initial catalog model faithfully mirrored MusicBrainz's normalized entities (`Artist → ReleaseGroup → Release → Track → Recording → AudioAsset`). In daily use as an **album-first collector's library**, four friction points surfaced:

1. **Release vs. ReleaseGroup noise:** ~90% of albums have only one concrete release, yet showing ReleaseGroups and Releases separately adds friction. Conversely, when multiple editions exist (e.g. an original 1959 pressing and a 2009 remaster), the user wants one preferred **default edition** and wants discographies sorted by the **original release year**, not the remaster's date.
2. **Deluxe / bonus-track bloat:** Collectors often own a deluxe or anniversary edition (e.g. *Kind of Blue: 50th Anniversary*) with extra live tracks or alternate takes, but prefer listening to the original album sequence without duplicating audio files on disk.
3. **Discography clutter (Studio vs. Live vs. Compilations / Collaborations):** Mixing live albums, EPs, singles, soundtracks, and compilation appearances into an artist's main album list makes discographies noisy — yet introducing a parallel album entity for compilations would duplicate releases, tracks, search, and playback.
4. **Classical music:** Classical collectors frequently own multiple performances of the same work (e.g. Chopin's *Nocturnes* by Rubinstein and by Pollini) and want to browse them together under **Chopin** without conflating composers with performing artists.

## Decision

### 1. Album-First Terminology & `ReleaseGroup` Extensions

- **UI naming:** `ReleaseGroup` is presented as **Album**, and `Release` is presented as **Album Release** (or **Edition**). Internal Rust/SQL/API names stay stable (`release_groups`, `releases`) to avoid breaking sync compatibility.
- Add two nullable, CRDT-synced columns to `release_groups` (additive migration `006_album_model.sql`, `schema_epoch = 1`):
  - `first_release_year INTEGER`: original album year (e.g. `1959`). Populated automatically from MusicBrainz `first-release-date` (or earliest known release date) during catalog import/scan, and editable by the user. Used for chronological discography sorting.
  - `default_release_id BLOB`: preferred `Release` for this album.
    - 1 release → implicitly default; clicking the Album opens that release directly.
    - >1 releases + default set → clicking the Album opens the default release directly, with an **"Editions (N)"** switcher to view/change editions.
    - >1 releases + no default set → clicking the Album opens the edition picker so the user can choose or star a default.

### 2. Virtual / Derived Editions (`derived_from_release_id`)

- Add nullable, CRDT-synced column `derived_from_release_id BLOB` to `releases` (and optional `country TEXT` for region display when picking catalog editions).
- A release with `derived_from_release_id != NULL` is a **virtual edition**: its `Track` rows point to the **existing `Recording`s** (and therefore existing `AudioAsset`s / files) of the owned source release — **zero duplicate audio files**.
- Users create a virtual edition by selecting a catalog release (listed oldest-first with year, country, track count, format, label), reviewing/adjusting the automatic track-to-recording mapping, and optionally marking the new virtual edition as the album's `default_release_id`.
- Virtual editions carry a clear UI badge (*"Virtual edition · uses files from …"*) so collectors always distinguish them from exact rips.

### 3. Discography Sections & "Appears On" Without a Parallel Album Table

- Extend `ReleaseGroupType` (`lossless_enum!`, zero migration needed) with `Compilation` and `Soundtrack`.
- Add a synced join table `release_group_contributors` (`id`, `release_group_id`, `artist_id`, `deleted`) for explicit album-level collaborators/contributors (e.g. split albums, soundtracks, compilations) in addition to implicit recording-level guest credits (`recordings.artist_id`).
- Keep single-artist track features simple: a featured artist on one track stays on the album artist's studio album without splitting the album.
- Artist pages group albums into distinct sections (hiding empty sections):
  1. **Albums** (studio `Album`, sorted by `first_release_year`)
  2. **Live Albums** (`Live`)
  3. **EPs & Singles** (`Ep`, `Single`)
  4. **Compilations & Soundtracks** (`Compilation`, `Soundtrack`, `Broadcast`, `Other`)
  5. **Appears On** (albums where the artist is a contributor or credited on a recording, not `release_group.artist_id`)

### 4. Dedicated `Composer` Entity Linked to Albums (`ReleaseGroup`)

- Add a synced `composers` table (`id`, `mbid`, `name`, `sort_name`, `disambiguation`, `deleted`) with `composers_fts` FTS5 index, and a synced many-to-many join table `release_group_composers` (`id`, `release_group_id`, `composer_id`, `deleted`).
- Linking composers at the **Album (`ReleaseGroup`)** level ensures all editions of *Chopin: Nocturnes* appear together under Chopin while many-to-many supports multi-composer albums (*Chopin & Debussy*).
- Composers are intentionally separate from `artists` (primarily for classical works; a person who is both performer and composer may exist in both without conflict).
- Library navigation gains a top-level mode switcher: **Artists | Albums | Composers**.

## Consequences

- **Positive:** 100% backward-compatible CRDT schema evolution (`schema_epoch = 1`); zero duplicated audio files for virtual editions; clean album-first browsing across Desktop, Web, and Android; classical composers and studio/live/compilation separation without duplicating core album/track/playback machinery.
- **Negative / Trade-offs:** Slightly richer Album/Artist detail queries (grouping by `primary_type` + contributor/composer joins), and virtual editions rely on track matching that may occasionally need manual track mapping in the preview dialog.
