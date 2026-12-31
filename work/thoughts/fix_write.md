# Settings cannot be saved where `chmod` is refused

**Status:** cause found, not fixed. Seen with v0.5.0 in Docker on 2026-12-31.

## Problem

Changing a setting in the Web UI fails with an error about write access to
`/data/config/dsot/config.toml`, although the user of the container owns the file
and can write everywhere in `/data`. The old file is left intact.

## Cause

`replace_file` in `crates/core/src/config/edit.rs` writes a temporary file, copies the
permissions of the original to it, and renames it over the original:

```rust
Ok(metadata) => file.set_permissions(metadata.permissions())?,
```

Some file systems refuse every `chmod`, even from the owner. The `?` then cancels the
whole save, and the error names `config.toml`, so it looks like missing write access.

This happens on ZFS datasets with NFSv4 ACLs and `aclmode=restricted`, as used by
TrueNAS. Reproduced on such a dataset as the owner of a new file:

| Operation | Result |
| --- | --- |
| create, write, rename | works |
| `chmod 770`, `chmod 600` | `Operation not permitted` (`EPERM`) |

The app's own error text was not compared with this; the cause follows from the code
and the test above.

## Affected code

- `config/edit.rs`, `replace_file`: used by `ConfigEditor` (settings in every UI) and by
  `files/remap.rs` (`dsot storage remap`).
- `files/tags.rs`, `write_verified`: also fails when `fs::set_permissions` does, so writing
  tags to music files on such a dataset should fail too. Not tested.

## Proposed fix

Treat copying permissions as best effort: ignore `ErrorKind::PermissionDenied` from
`set_permissions`, log it at `debug`, and continue. Keep every other error, and keep
failing when creating, writing, syncing, or renaming fails.

```rust
match file.set_permissions(metadata.permissions()) {
    Err(error) if error.kind() == ErrorKind::PermissionDenied => {
        log::debug!("cannot copy the permissions of {}: {error}", path.display());
    }
    result => result?,
}
```

Credentials: the temporary file is created with mode `0600`, so without the copy it is
private on ordinary file systems. With inherited ACLs the folder decides who has access,
as it already does for any new file there.

## Open questions

- Should `write_verified` in `tags.rs` do the same? If the copy is skipped, a music file
  could become private and unreadable for other programs, such as a media server. Check
  which mode `Staged` creates files with.
- Do other file systems (SMB, FUSE) refuse with a different error, such as `Unsupported`?

## Verification

- A unit test in `config/edit/tests.rs` that a refused permission copy does not stop the
  save. `chmod` is hard to refuse in a temporary folder, so move the decision into a small
  function that takes the `io::Result`: `PermissionDenied` is accepted, others are not.
- Existing tests still pass: `cargo test -p dsot-core config`
- By hand: change a setting in the Web UI with `/data` on a ZFS dataset with
  `aclmode=restricted`, and check that it survives a restart.

## Workarounds

- Edit `config.toml` directly and restart dsot.
- Set `aclmode=passthrough` on the dataset. This affects every program that uses it.
