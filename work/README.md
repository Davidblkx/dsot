# Work Pipeline

This directory tracks DSOT ideas, feature designs, and executable tasks through three stages:

1. **`thoughts/`** — Raw ideas, open questions, spikes, and rough notes that may evolve into plans.
2. **`plans/`** — Full feature specifications describing goals, data/sync/schema impacts, edge cases, and verification criteria. Plans are broken down into tasks.
3. **`tasks/`** — Small, self-contained implementation tasks derived from a plan, sized and specified clearly enough to be executed reliably by smaller models or in short focused sessions.

## Conventions

- Use Markdown files with clear, descriptive filenames (e.g., `001-domain-model-v1.md` or `2026-12-29-sync-schema-evolution.md`).
- Every file in `tasks/` should list:
  - **Context & parent plan** (link to `work/plans/...`)
  - **Scope** (exact files/modules to touch and what is out of scope)
  - **Acceptance criteria** (observable behavior and invariants)
  - **Verification** (exact `cargo test` / CLI commands to run)
