<script lang="ts">
  import type { ImportReport } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional, plural, providerName } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import { inboxCount } from '../lib/stores/inbox.svelte'
  import FolderField from './FolderField.svelte'
  import Loading from './Loading.svelte'
  import Modal from './Modal.svelte'

  interface Props {
    /** Managed volumes to import into. */
    volumes: string[]
    onclose: () => void
    onimported: () => unknown
  }
  let { volumes, onclose, onimported }: Props = $props()
  const client = useClient()
  const providers = new Loader(() => client.catalogProviders())
  const importing = new Action()
  // svelte-ignore state_referenced_locally
  let volume = $state(volumes[0] ?? '')
  let path = $state('')
  let provider = $state('')
  let releaseId = $state('')
  let writeTags = $state(false)
  let asIs = $state(false)
  let report = $state.raw<ImportReport | null>(null)
  let problems = $derived([
    ...(report?.errors ?? []),
    ...(report?.imported.flatMap((album) => album.errors) ?? []),
  ])

  async function run(dryRun: boolean) {
    report = null
    await importing.run(async () => {
      report = await client.importDirectory({
        path,
        volume,
        provider: optional(provider),
        release_id: optional(releaseId),
        write_tags: writeTags,
        as_is: asIs,
        dry_run: dryRun,
      })
      if (!dryRun) await Promise.all([onimported(), inboxCount.refresh(client)])
    })
  }
</script>

<Modal title="Import folder" {onclose}>
  <form
    class="stack tight"
    onsubmit={(event) => {
      event.preventDefault()
      void run(false)
    }}
  >
    <FolderField
      label="Folder"
      bind:value={path}
      required
      hint={client.capabilities.canPickNativeFolder
        ? undefined
        : 'Full path on the device that runs DSOT. The files are copied.'}
    />
    <Loading of={providers}>
      {#snippet children(all)}
        <div class="fields">
          <label class="field">
            <span>Into</span>
            <select bind:value={volume} required>
              {#each volumes as name (name)}<option>{name}</option>{/each}
            </select>
          </label>
          <label class="field">
            <span>Catalog</span>
            <select bind:value={provider} disabled={asIs}>
              <option value="">All, until one matches</option>
              {#each all.filter((catalog) => catalog.available) as { name } (name)}
                <option value={name}>{providerName(name)}</option>
              {/each}
            </select>
          </label>
          <label class="field">
            <span>Release</span>
            <input
              bind:value={releaseId}
              disabled={asIs}
              placeholder="Optional, like deezer:302127"
            />
          </label>
        </div>
      {/snippet}
    </Loading>
    <label class="check">
      <input type="checkbox" bind:checked={writeTags} />
      <span>Write the metadata of the release into the copies</span>
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={asIs} />
      <span>Trust the tags of the files and do not ask any catalog</span>
    </label>
    <div class="row">
      <button class="button primary" disabled={importing.busy || volume === ''}>
        {importing.busy ? 'Working…' : 'Import'}
      </button>
      <button
        class="button"
        type="button"
        disabled={importing.busy || volume === '' || path === ''}
        onclick={() => run(true)}
      >
        Preview
      </button>
    </div>
  </form>
  {#if importing.error}<p class="notice error" role="alert">{importing.error}</p>{/if}
  {#if report}
    <section class="stack tight" aria-label="Result" role="status">
      <h3>{report.dry_run ? 'Would import' : 'Imported'}</h3>
      <ul class="list">
        {#each report.imported as album (album.source_dir + album.title)}
          {const present = $derived(
            album.files.filter((file) => file.status === 'already_present').length,
          )}
          <li>
            <span class="grow">
              {#if album.release_id}
                <a href="/releases/{album.release_id}">{album.title}</a>
              {:else}{album.title}{/if}
              <span class="muted">{album.artist}</span>
            </span>
            <span class="muted small">
              {plural(album.files.length, 'file')}{present > 0
                ? `, ${present} skipped as already there`
                : ''}
            </span>
          </li>
        {:else}
          <li class="muted">No album.</li>
        {/each}
      </ul>
      {#if report.inbox.length > 0}
        <h3>
          {#if report.dry_run}Would go to the inbox{:else}
            <a href="/inbox">Waiting in the inbox</a>{/if}
        </h3>
        <ul class="list">
          {#each report.inbox as album (album.source_dir + album.album)}
            <li>
              <span class="grow">{album.album}</span>
              <span class="muted small">{album.reason}</span>
            </li>
          {/each}
        </ul>
      {/if}
      {#each problems as { path, error }, index (index)}
        <p class="muted">{path}: {error}</p>
      {/each}
    </section>
  {/if}
</Modal>
