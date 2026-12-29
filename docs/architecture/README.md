# Architecture Documentation

DSOT architecture documentation follows a lightweight C4 layout:

- `L1-context.md` — System context: users, personal devices, optional home node, external metadata providers, and file storage backends.
- `L2-containers.md` — Workspace crates, runtime processes, storage, and transport boundaries.
- `L3-components/` — Focused docs for major internal modules (`model`, `storage`, `sync`, `network`, `files`, `cli`) written as each subsystem takes shape.

Keep documentation concise and accurate to the code that exists (clearly tag planned items rather than presenting unbuilt abstractions as implemented).
