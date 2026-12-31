# Importing, Organizing & Tagging Music

DSOT can scan existing folders read-only, or automatically import new downloads into a managed volume, match them against online catalogs, organize filenames cleanly, and optionally write tags back to disk.

## 1. Read-Only Indexing (`dsot file scan`)

If you already have an organized music folder and want DSOT to index it without touching a single file:

1. Add it as a `read_only` volume in `config.toml` (or **Settings → Storage**).
2. Run `dsot file scan` (or click **Scan** in the UI).

DSOT reads embedded audio tags with `lofty`, hashes each file with BLAKE3, and links it into your catalog.

While it runs, the [Activity](./artists-and-activity.md#activity) button shows how far it is and lets you cancel it. The same goes for imports and organizing.

## 2. Automatic Album Import (`dsot file import`)

When you download or rip new albums into a staging folder (e.g., `~/Downloads`), DSOT can group files into albums, look them up across your configured catalog providers (**Deezer → MusicBrainz → Discogs**), and import them cleanly into a managed volume:

```bash
# Preview what DSOT will match and where files will go
dsot file import ~/Downloads --dry-run

# Copy matched albums into the default managed volume (use --move to move instead)
dsot file import ~/Downloads
```

### Handling Ambiguous or Unmatched Albums

If an album does not have a high-confidence automatic match, DSOT does **not** guess blindly—it leaves the files untouched and creates an **Inbox** entry with up to 6 suggested releases from your catalog providers.

You can then resolve it explicitly:

```bash
# Import using a specific provider release ID
dsot file import ~/Downloads/MyAlbum --release-id deezer:302127
dsot file import ~/Downloads/MyAlbum --release-id discogs:249504
dsot file import ~/Downloads/MyAlbum --mbid <MUSICBRAINZ_RELEASE_UUID>

# Restrict automatic matching to one provider
dsot file import ~/Downloads/MyAlbum --provider discogs

# Or import trusting the files' embedded tags as-is (no online lookup)
dsot file import ~/Downloads/MyAlbum --as-is
```

In the Web, Desktop, and Android UIs, open **Inbox** to see suggested matches and click **Import & Resolve** in one step.

## 3. Structured File Organization (`dsot file organize`)

Every `managed` local volume has a configurable `layout` template:

```toml
[storage.local.default]
mode = "managed"
layout = "{album_artist}/{year} - {album}/{disc_prefix}{track:02} - {title}.{ext}"
```

Available template placeholders:

| Placeholder | Description |
| --- | --- |
| `{artist}` | Track artist name |
| `{album_artist}` | Release / album artist name |
| `{album}` | Release title |
| `{year}` | Release year (e.g. `1997`) |
| `{disc}` | Disc number |
| `{disc_prefix}` | `1-` when multi-disc, empty for single-disc releases |
| `{track}` / `{track:02}` | Track number (supports zero-padding like `:02`) |
| `{title}` | Track title |
| `{ext}` | Original lowercase file extension (`flac`, `mp3`, `opus`, …) |

Always preview before moving files:

```bash
dsot file organize --dry-run
dsot file organize --volume default
```

## 4. Opt-In Tag Writing (`dsot file write-tags`)

DSOT **never** modifies audio file tags unless you explicitly run `dsot file write-tags` (or check **Write tags** during import/organize):

```bash
dsot file write-tags --volume default --dry-run
dsot file write-tags --volume default
```

- Only files on `managed` volumes with `no_metadata = false` are updated.
- If an asset also has a copy on any `no_metadata = true` storage (such as S3), DSOT skips rewriting its tags so the content hash stays consistent across storage backends.
