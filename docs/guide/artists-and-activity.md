# Cleaning Up Artists & Watching Activity

## Merging Duplicate Artists

Imports from different sources can leave you with "AC/DC" and "ACDC", or with "Simon & Garfunkel" and "Simon and Garfunkel". In the library, open **Merge & enrich**:

- **Suggested duplicates** lists artists that share a name, an alias, or a MusicBrainz id. Capital letters, punctuation, and a leading "The" make no difference. **Review & merge** shows the group.
- To merge artists that DSOT does not suggest, tick two or more of them and choose **Merge selected**.

Before anything changes, you choose which artist stays, untick those that are somebody else, and see the new aliases and the number of releases.

What a merge does:

- Release groups, recordings, aliases, and catalog ids move to the artist that stays.
- The names of the others become aliases, so search, scans, and later imports still find the artist by them.
- An empty sort name, disambiguation, or MusicBrainz id is filled from the others.
- **Audio files are not modified, moved, or deleted.** Run [organize](./importing-and-organizing.md#3-structured-file-organization-dsot-file-organize) or [write tags](./importing-and-organizing.md#4-opt-in-tag-writing-dsot-file-write-tags) afterwards if folders and tags should follow.
- It [syncs](./sync.md) to all of your devices like any other change. It cannot be undone.

From the command line:

```bash
dsot artist duplicates                         # suggestions, with their ids
dsot artist merge <TARGET_ID> <SOURCE_ID>...   # the first one stays
```

## Completing an Artist from a Catalog

**Enrich from catalog** on the page of an artist looks for it in your [catalogs](./catalogs-and-inbox.md). If one of them does not answer, you see why, and the results of the others.

Choose a result to compare it with what you have. Empty fields are ticked, and those that would replace something are not. Nothing changes until you choose **Apply**. A replaced name is kept as an alias.

```bash
dsot artist enrich <ID> --dry-run             # only show what would change
dsot artist enrich <ID>                       # fill empty fields
dsot artist enrich <ID> --from deezer:115     # use exactly this artist
dsot artist enrich <ID> --overwrite           # also replace what is there
```

Without `--from`, the command only goes on if exactly one result has the same name. Otherwise it lists the candidates.

## Activity

The **Activity** button at the top shows how many scans, imports, syncs, mirror runs, and organize runs are going on. Click it for details:

- **Running** tasks show their progress and the current file or device. Without a known end, the bar only shows that something is going on.
- **Cancel** stops a task before the next file or album. What is done stays done: files that were indexed, imported, or copied are kept, and a cancelled scan never removes missing files from the library. A sync stops right away and goes on with the rest next time.
- **Recent** shows what finished, was cancelled, or failed, and why. The list is only kept in memory and is empty after DSOT was started again.

Automatic syncs and mirror runs that had nothing to do are not listed. Every device only shows its own tasks.
