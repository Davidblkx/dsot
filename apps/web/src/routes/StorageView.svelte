<script lang="ts">
  import CachePanel from '../components/CachePanel.svelte'
  import ImportModal from '../components/ImportModal.svelte'
  import Loading from '../components/Loading.svelte'
  import MirrorPanel from '../components/MirrorPanel.svelte'
  import OrganizeModal from '../components/OrganizeModal.svelte'
  import type { ScanReport, StorageStatus } from '../lib/client'
  import { useClient } from '../lib/context'
  import { plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'

  const client = useClient()
  const storages = new Loader(() => client.storageStatus())
  const scanning = new Action()
  let report = $state.raw<ScanReport | null>(null)
  let importing = $state(false)
  let organizing = $state<string | null>(null)
  const KINDS = {
    local: 'Folder',
    s3: 'S3 bucket',
    cache: 'Downloads',
    peers: 'Paired devices',
  }

  async function scan(volume?: string) {
    await scanning.run(async () => {
      report = await client.storageScan(volume === undefined ? {} : { volumes: [volume] })
      await storages.reload()
    })
  }

  const isManaged = (storage: StorageStatus) =>
    storage.kind === 'local' && storage.mode === 'managed'
</script>

<div class="row between">
  <h1>Storage</h1>
  <div class="row">
    <button class="button" disabled={scanning.busy} onclick={() => scan()}>
      {scanning.busy ? 'Scanning…' : 'Scan all'}
    </button>
    <button class="button primary" onclick={() => (importing = true)}>Import folder</button>
  </div>
</div>
{#if scanning.error}<p class="notice error" role="alert">{scanning.error}</p>{/if}
{#if report}
  <div class="notice" role="status">
    <p>
      Scanned {plural(report.scanned, 'file')} in {report.volumes_scanned.join(', ') ||
        'no folder'}:
      {report.added} new, {report.updated} changed, {report.pruned} gone.
      {#if report.inbox_queued > 0}
        <a href="/inbox">{plural(report.inbox_queued, 'new inbox entry', 'new inbox entries')}</a>
      {/if}
    </p>
    {#each report.volumes_skipped as { volume, reason } (volume)}
      <p class="muted">{volume} was skipped: {reason}</p>
    {/each}
    {#each report.errors as { path, error } (path)}
      <p class="muted">{path}: {error}</p>
    {/each}
  </div>
{/if}
<Loading of={storages}>
  {#snippet children(all)}
    <ul class="cards">
      {#each all as storage (storage.name)}
        <li class="card" aria-label={storage.name}>
          <div class="row between">
            <h2>{storage.name.replace(/^_/, '')}</h2>
            {#if storage.health.status === 'available'}
              <span class="badge success">available</span>
            {:else}
              <span class="badge error">unavailable</span>
            {/if}
          </div>
          {#if storage.health.status === 'unavailable'}
            <p class="muted">{storage.health.reason}</p>
          {/if}
          {#if storage.location}<p class="mono muted">{storage.location}</p>{/if}
          <div class="row">
            <span class="badge">{KINDS[storage.kind] ?? storage.kind}</span>
            <span class="badge">{storage.mode === 'managed' ? 'managed' : 'read-only'}</span>
            <span class="badge" title="Lower is tried first">priority {storage.priority}</span>
            {#if storage.no_metadata}
              <span class="badge info" title="Tags are never written to these files">
                tags protected
              </span>
            {/if}
            {#if storage.auto_mirror}
              <span class="badge info" title="Gets a copy of every file">auto-mirror</span>
            {/if}
          </div>
          {#if storage.file_count !== null}
            <p class="muted">
              {plural(storage.file_count, 'file')}{storage.mirror_pending
                ? `, ${storage.mirror_pending} still to mirror`
                : ''}
            </p>
          {/if}
          {#if storage.kind === 'local'}
            <div class="row">
              <button
                class="button small"
                disabled={scanning.busy}
                aria-label="Scan {storage.name}"
                onclick={() => scan(storage.name)}
              >
                Scan
              </button>
              {#if isManaged(storage)}
                <button
                  class="button small"
                  aria-label="Organize {storage.name}"
                  onclick={() => (organizing = storage.name)}
                >
                  Organize…
                </button>
              {/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    {#if importing}
      <ImportModal
        volumes={all.filter(isManaged).map((storage) => storage.name)}
        onclose={() => (importing = false)}
        onimported={storages.reload}
      />
    {/if}
  {/snippet}
</Loading>
<MirrorPanel onprogress={storages.reload} />
<CachePanel />
{#if organizing !== null}
  <OrganizeModal volume={organizing} onclose={() => (organizing = null)} />
{/if}
