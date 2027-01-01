# Catalog Providers & Inbox Triage

DSOT supports multiple online music catalogs out of the box—**Deezer**, **MusicBrainz**, and **Discogs**—and tries them in configurable fallback order.

## How the Provider Chain Works

By default, DSOT searches catalogs in this order:

```toml
[catalog]
providers = ["deezer", "musicbrainz", "discogs"]
```

Check which providers are currently active and ready:

```bash
dsot catalog providers
```

- **Deezer:** Enabled by default, requires no API key, fast and reliable for mainstream digital releases.
- **MusicBrainz:** Enabled by default, rate-limited to 1 request/second with automatic retry on `429`/`503`/`509`. Set `musicbrainz.contact = "you@example.com"` in `config.toml`, or under **Settings → Catalogs** for all your devices, per MusicBrainz etiquette.
- **Discogs:** Great for vinyl, physical reissues, and niche editions. Requires a free [Discogs personal access token](https://www.discogs.com/settings/developers):
  ```bash
  export DSOT_DISCOGS_TOKEN="your_token_here"
  ```
  Or enter it under **Settings → Catalogs**, and all your paired devices [use it](./sync.md#synced-settings).
  Without a token, Discogs is cleanly skipped in the chain.

## Searching & Importing Metadata Directly

You can add artists and releases to your catalog even before you own digital files (for example, to catalog vinyl/CDs or build a wishlist):

```bash
# Search across the provider chain (or restrict with --provider)
dsot catalog search "OK Computer" --artist "Radiohead"
dsot catalog search "Trust" --artist "Low" --provider deezer

# Import a specific release into your library
dsot catalog import deezer:302127
dsot catalog import discogs:249504
dsot catalog import musicbrainz:<RELEASE_MBID>
```

The legacy `dsot mb search` and `dsot mb import` commands continue to work as shortcuts for MusicBrainz.

## Inbox Triage

The **Inbox** is DSOT's capture-now, sort-later queue. Items arrive in the Inbox in two ways:

1. **Automatically:** When `dsot file import` (or **Storage → Import folder**) cannot confidently match an album folder, it creates a `pending` Inbox item with up to 6 suggested catalog releases (`deezer:...`, `musicbrainz:...`, `discogs:...`).
2. **Manually:** Capture an album recommendation, concert note, or purchase reminder from anywhere:
   ```bash
   dsot inbox add "Check out Swans - Soundtracks for the Blind vinyl reissue"
   ```

Manage Inbox items from the UI (**Inbox** tab) or CLI:

```bash
dsot inbox list                         # list pending items
dsot inbox list --status resolved       # filter by pending, resolved, or failed
dsot inbox resolve <ITEM_ID> <ENTITY_ID>
dsot inbox fail <ITEM_ID> --reason "Bootleg not in online catalogs"
dsot inbox reopen <ITEM_ID>
dsot inbox delete <ITEM_ID>
```
