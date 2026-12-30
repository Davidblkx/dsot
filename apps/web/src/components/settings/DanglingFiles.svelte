<script lang="ts">
  import type { DanglingFilesReport, DeleteDanglingReport } from '../../lib/client'
  import { useClient } from '../../lib/context'
  import { bytes, plural } from '../../lib/format'
  import { Action } from '../../lib/loader.svelte'
  import Confirm from '../Confirm.svelte'

  const SHOWN = 200
  const client = useClient()
  const checking = new Action()
  let found = $state.raw<DanglingFilesReport | null>(null)
  let deleted = $state.raw<DeleteDanglingReport | null>(null)

  const check = () =>
    checking.run(async () => {
      deleted = null
      found = await client.findDanglingFiles()
    })

  /** Exactly the files that were shown. */
  async function remove(report: DanglingFilesReport) {
    const files = report.files.map(({ volume, relative_path }) => ({ volume, relative_path }))
    deleted = await client.deleteDanglingFiles(files)
    found = null
  }
</script>

<section class="card" aria-label="Dangling files">
  <div class="row between">
    <h2>Dangling files</h2>
    <button class="button small" type="button" disabled={checking.busy} onclick={check}>
      {checking.busy ? 'Checking…' : 'Check for dangling files'}
    </button>
  </div>
  <p class="muted">
    Audio files in managed folders that are not in the library, such as those left behind when this
    device joined another network. Files that were never scanned are found too, so
    <a href="/storage">scan</a> first to keep them. Read-only folders are never checked.
  </p>
  {#if checking.error}<p class="notice error" role="alert">{checking.error}</p>{/if}
  {#if found}
    {#each found.volumes_skipped as { volume, reason } (volume)}
      <p class="muted">{volume} was skipped: {reason}</p>
    {/each}
    {#if found.files.length === 0}
      <p role="status">No dangling files found.</p>
    {:else}
      {const report = $derived(found)}
      <p role="status">
        {plural(report.files.length, 'file')}, {bytes(report.total_bytes)} in total
      </p>
      <ul class="files">
        {#each report.files.slice(0, SHOWN) as file (`${file.volume}/${file.relative_path}`)}
          <li>
            <span class="mono">{file.volume}/{file.relative_path}</span>
            <span class="muted small">{bytes(file.size_bytes)}</span>
          </li>
        {/each}
        {#if report.files.length > SHOWN}
          <li class="muted">and {plural(report.files.length - SHOWN, 'more file')}</li>
        {/if}
      </ul>
      <div class="row">
        <Confirm
          label="Delete dangling files"
          title="Delete {plural(report.files.length, 'file')}?"
          confirm="Delete for good"
          action={() => remove(report)}
        >
          This frees {bytes(report.total_bytes)} on this device. The files cannot be restored.
        </Confirm>
      </div>
    {/if}
  {/if}
  {#if deleted}
    <p role="status">
      Deleted {plural(deleted.deleted_count, 'file')}, {bytes(deleted.freed_bytes)} freed.
    </p>
    {#each deleted.skipped as reason (reason)}<p class="muted">Kept {reason}</p>{/each}
  {/if}
</section>

<style>
  .files {
    display: grid;
    gap: var(--space-1);
    max-height: 320px;
    overflow: auto;
    overflow-wrap: anywhere;
  }
</style>
