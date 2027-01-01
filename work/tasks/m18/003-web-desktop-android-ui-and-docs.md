# Task 003: Web, Desktop & Android "Synced Across Devices" Settings UI + Docs

- **Index:** [work/tasks/m18/index.md](./index.md)
- **Parent Plan:** [Plan 018](../../plans/018-milestone-18-network-synced-settings.md)
- **Depends On:** [Task 002](./002-cli-http-desktop-and-ffi-synced-settings.md)

## Scope

### In Scope
1. **Web & Desktop Settings UI (`apps/web/src/components/settings/`, `apps/web/src/lib/client/types.ts`, `apps/web/tests/`):**
   - Update `ConfigView` TypeScript type with the synced/env-override metadata from Task 002 (and update `apps/web/tests/fakes.ts`).
   - Add a clear **"Synced across devices"** badge + brief explanation on the **Playback**, **Catalogs** (including MusicBrainz & Discogs), and **GitHub** sections in Settings so users know those changes propagate to all paired devices automatically (while Storage, Network, Device, Logging, and Server remain local to this device).
   - If any synced setting is currently overridden by a `DSOT_*` environment variable on this device, display a subtle note indicating the local env override.
   - Vitest tests covering the synced badges and saving synced Playback/Catalogs/GitHub settings.
2. **Android Settings UI (`apps/android/app/src/main/java/pt/davidpires/dsot/ui/settings/`):**
   - Add the same **"Synced across devices"** badge/caption on **Playback**, **Catalogs**, and **GitHub** sections in `SettingsScreen.kt` / `SettingsSections.kt` / `PlaybackSection.kt` + unit tests.
3. **Documentation (`docs/`):**
   - Update `docs/reference/configuration.md` and `docs/guide/sync.md` to clearly document:
     - Which settings sync across all paired devices vs. stay device-local in `config.toml` (noting that personal Discogs/GitHub tokens sync only over encrypted Iroh between your own paired devices, while `http_auth.json` and S3 configs stay local).
     - Exact precedence: `DSOT_*` env var > Synced library setting (SQLite) > `config.toml` fallback > built-in default.

### Non-Goals
- Adding new synced settings beyond the list in Plan 018.

## Acceptance Criteria & Edge Cases
- Web/Desktop and Android clearly distinguish synced sections (**Playback**, **Catalogs**, **GitHub**) from device-local sections (**Device & Logging**, **Storage**, **Network**, **Server**).
- All relative Markdown links across `docs/` resolve cleanly.
- `svelte-check`, `prettier --check`, `vitest run`, `vite build`, and Android `:app:testDebugUnitTest :app:lintDebug` all pass cleanly.

## Verification Commands
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test
npm --prefix apps/web run build
cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug
```
