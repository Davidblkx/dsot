# Albums, Editions & Composers

## Albums and Their Releases

An **album** is the work itself, such as *Kind of Blue*. An **album release** is one version of it that came out: the LP of 1959, or a deluxe CD fifty years later. An album can have any number of releases, called its **editions**. Each one has its own track list, date, country, label, and format. (The command line and the HTTP API call an album a *release group*.)

The library has three tabs: **Artists**, **Albums**, and **Composers**. DSOT remembers the last one on each device. Albums can be sorted by title, by year, or by what was added last.

**Edit album** changes what all editions have in common:

- **Original year:** when the music first came out. Catalogs fill it if they know it. Without it, lists show the year of the earliest release you have.
- **Type:** studio album, live album, EP, single, compilation, soundtrack, and so on.
- **Composers** and **contributing artists**, see below.

## The Page of an Artist

Albums are grouped: **Albums**, **Live Albums**, **EPs & Singles**, **Compilations & Soundtracks**, and **Appears On**. Empty groups are not shown. Albums of an unknown type are listed under **Albums**, as files often do not say what they belong to; change the type with **Edit album**.

**Appears On** lists albums by others. An album is there if one of its tracks is by the artist, or if you add the artist as a **contributing artist** of it. The album still belongs to its own artist.

## The Default Edition

If an album has one edition, it opens right away. If it has several, you see them all until you choose **Set as default** for one. From then on the album opens with it, and **Editions** on its page leads to the others. **Clear default** takes the choice back. The choice [syncs](./sync.md) to your other devices. Android Auto also lists only the default edition; without one, it lists them all.

## The Original Track List from a Deluxe Release

Suppose you only own the deluxe release, with the original album plus a dozen outtakes, but want to see and play the album as it first was. Create a **virtual edition**:

1. Open the release that has the files, and choose **Create edition from catalog**.
2. Choose the original release. The [catalogs](./catalogs-and-inbox.md) list what they know, the oldest first. MusicBrainz knows all releases of an album if it is the album's source; otherwise DSOT searches by title.
3. Check what plays for each track. DSOT marks each match as **exact** or **likely**. A track marked **unmatched** can't be played unless you choose something for it.
4. Leave **Set as default edition for this album** ticked to open the album with it.

The new edition plays **the files you already have**. Nothing is copied, downloaded, or changed, and no space is used. The files keep the name and tags of the release they came from. To undo it, delete the virtual edition; the other release and its files stay.

```bash
dsot release create-edition <RELEASE_ID> --from musicbrainz:<ID> --set-default
```

The command line uses the suggested matches as they are.

## Composers

For classical music, film scores, or jazz standards, the composer can matter more than the performer. Composers are separate from artists. Add them in the **Composers** tab, then choose them with **Edit album**. The page of a composer lists the albums, whoever performs them, and the search finds composers too.

DSOT does not get composers from files or catalogs; you add them yourself.

```bash
dsot composer add "Frédéric Chopin" --sort-name "Chopin, Frédéric"
dsot album set-composers <ALBUM_ID> <COMPOSER_ID>...   # replaces the ones before
```
