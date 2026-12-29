# Work Pipeline

This directory tracks DSOT ideas, feature designs, and executable tasks through three stages:

1. **`thoughts/`** — Raw ideas, open questions, spikes, and rough notes that may evolve into plans.
2. **`plans/`** — Full feature specifications describing goals, data/sync/schema impacts, edge cases, and verification criteria. Plans are broken down into tasks.
3. **`tasks/`** — Small, self-contained implementation tasks derived from a plan, sized and specified clearly enough to be executed reliably by smaller models or in short focused sessions.

## Milestone Planning Loop

Every milestone or major feature follows a gated 5-step loop:

1. **Discuss objectives** — align on goals and non-goals against the project North Star.
2. **Drill on questions** — surface trade-offs, edge cases, and architectural forks.
3. **Write ADRs & plan** — document decisions in `docs/adr/` and the full design in `work/plans/`.
4. **Wait for review** — pause for explicit user approval of the plan before splitting it into tasks.
5. **Write tasks** — create scoped, self-contained tasks under `work/tasks/<milestone>/` with an `index.md` (instructions, checklist, and Spec Changes & Deviations Log).

## Conventions

- Use Markdown files with clear, descriptive filenames (e.g., `001-domain-model-v1.md` or `2026-12-29-sync-schema-evolution.md`).
- Group milestone tasks into subfolders under `work/tasks/<milestone>/` (e.g., `work/tasks/m1/`) with an `index.md` containing implementor instructions, task status/dependency tracking, and a **Spec Changes & Deviations Log**.
- Every task file in `work/tasks/` should list:
  - **Context & parent plan** (link to `work/plans/...` and milestone `index.md`)
  - **Scope** (exact files/modules to touch and what is out of scope)
  - **Acceptance criteria** (observable behavior and invariants)
  - **Verification** (exact `cargo test` / CLI commands to run)
