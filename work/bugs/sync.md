# Sync & Pairing Bugs

## A third device stays unknown, and pairing with it can fail

- **Status:** Open
- **Found:** 2026-12-30, in exploratory tests on `main` (v0.2.0 plus uncommitted M11 work, which does not touch pairing or sync)

### Reported

1. Pair X and Y.
2. Pair Z and Y.
3. X never shows Z in its UI.
4. Pairing X and Z fails, saying something like "device already exists" (the exact text was not recorded).

### Problem 1: X does not learn about Z (reproduced)

When Z joins through Y, only Z and Y sync. The entry of Z in `paired_devices` is a normal synced record, but nothing tells X about it: devices only sync right after pairing (the new device with the one that made the ticket) or when the user asks for it.

Z appeared on X as soon as X synced with Y.

**Workaround:** *Sync all* on X.

### Problem 2: pairing X and Z fails (partly explained)

The likely message is the one of `DsotError::LibraryAlreadyBound`: "this device already belongs to library …, cannot join library …".

The device that enters a ticket joins the library of the device that made it. `DsotStore::check_can_join` refuses that if the libraries differ and the joining device has any synced data. The entries of paired devices count as data, so a device that was paired once is never empty again.

| Ticket made by | Entered on | Result |
| --- | --- | --- |
| X or Y (paired) | Z, new and empty | Works |
| Z, new and empty | X or Y (paired) | **Fails**, although Z has nothing to lose |
| X or Y (paired) | Z, with its own data | Fails, as intended: libraries are not merged |
| X or Z, both in the same library | the other one | Works |

**Workaround:** make the ticket on X or Y and enter it on Z, which has to be empty.

**Still open:** if Z had really joined through Y, pairing X and Z worked in every order that was tried. So the report suggests that Z was still in its own library. To find out:

- Does Y list Z, and does Z list Y?
- What is the exact error?
- Which device made each ticket, and did Z have data before?

### How it was reproduced

A temporary test, since removed, with three `DsotNode`s on one machine without relays, like `crates/core/tests/iroh_sync.rs`. It tried both directions of each pairing (X–Y, Z–Y, X–Z), with an artist on none or one of the devices beforehand.

### Relevant code

- `crates/core/src/app/devices.rs`: `App::pair` and `App::sync`, the only places where the app starts a sync
- `crates/core/src/network/pairing.rs`: the handshake, and who registers whom
- `crates/core/src/storage/mod.rs`: `check_can_join`, `join_library`, `is_empty`
- `crates/core/src/error.rs`: `LibraryAlreadyBound`

### Ideas for a fix (not decided)

- After a device joined and synced, the device that made the ticket syncs with its other devices. Devices also sync when they start, for those that were offline.
- Let an empty device make the ticket too: it then joins the library of the device that enters it. This changes the pairing protocol (`/dsot/pair/1`), so older versions have to be considered.
- Say in the error what to do ("make the ticket on this device and enter it on the new one") instead of showing library ids.
