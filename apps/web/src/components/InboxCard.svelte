<script lang="ts">
  import type { InboxEntry, SearchResults } from '../lib/client'
  import { useClient } from '../lib/context'
  import { Action } from '../lib/loader.svelte'
  import Confirm from './Confirm.svelte'
  import FormModal from './FormModal.svelte'

  let { item, onchange }: { item: InboxEntry; onchange: () => Promise<void> } = $props()
  const client = useClient()
  const task = new Action()
  const COLORS: Record<string, string> = {
    pending: 'warning',
    resolved: 'success',
    failed: 'error',
  }
  let resolving = $state(false)
  let query = $state('')
  let found = $state.raw<SearchResults | null>(null)
  let target = $state('')
  let choices = $derived(
    found === null
      ? []
      : [
          ...found.releases.map(({ id, title }) => ({ id, label: `Album release: ${title}` })),
          ...found.artists.map(({ id, name }) => ({ id, label: `Artist: ${name}` })),
          ...found.release_groups.map(({ id, title }) => ({ id, label: `Album: ${title}` })),
          ...found.recordings.map(({ id, title }) => ({ id, label: `Recording: ${title}` })),
        ],
  )

  const run = (action: () => Promise<unknown>) =>
    task.run(async () => {
      await action()
      await onchange()
    })

  /** With the files if they are here, or only the release. */
  async function importSuggestion(ref: string) {
    if (item.album?.is_here) {
      const report = await client.importDirectory({
        path: item.album.source_dir,
        release_id: ref,
      })
      const problem = [...report.errors, ...report.imported.flatMap((album) => album.errors)][0]
      if (problem) throw new Error(`${problem.path}: ${problem.error}`)
      // Importing the files closes the entry itself.
      return
    }
    const { release } = await client.catalogImport(ref)
    await client.resolveInboxItem(item.id, release.id)
  }

  async function search() {
    found = await client.search(query)
    target = choices[0]?.id ?? ''
  }

  async function resolve() {
    if (target === '') throw new Error('Search for an entry of the library and choose it.')
    await client.resolveInboxItem(item.id, target)
    await onchange()
  }
</script>

<article class="card">
  <div class="row">
    <span class="badge">{item.kind}</span>
    <span class="badge {COLORS[item.status] ?? ''}">{item.status}</span>
    <span class="grow text">{item.album?.title ?? item.content}</span>
  </div>
  {#if item.album}
    <p class="mono muted">{item.album.source_dir}</p>
    {#if !item.album.is_here}<p class="muted small">The files are not on this device.</p>{/if}
  {/if}
  {#if item.status === 'pending' && item.album && item.album.suggestions.length > 0}
    <ul class="stack tight" aria-label="Suggested releases">
      {#each item.album.suggestions as ref (ref)}
        <li class="row">
          <span class="mono grow">{ref}</span>
          <button
            class="button small"
            disabled={task.busy}
            aria-label="Import {ref} and resolve"
            onclick={() => run(() => importSuggestion(ref))}
          >
            Import & resolve
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if task.error}<p class="notice error" role="alert">{task.error}</p>{/if}
  <div class="row">
    {#if item.status === 'pending'}
      <button class="button small" onclick={() => (resolving = true)}>Resolve…</button>
      <button
        class="button small"
        disabled={task.busy}
        onclick={() => run(() => client.failInboxItem(item.id))}
      >
        Mark as failed
      </button>
    {:else}
      <button
        class="button small"
        disabled={task.busy}
        onclick={() => run(() => client.reopenInboxItem(item.id))}
      >
        Reopen
      </button>
    {/if}
    <Confirm
      label="Delete"
      title="Delete this entry?"
      action={async () => {
        await client.deleteInboxItem(item.id)
        await onchange()
      }}
    >
      It disappears on all of your devices. Files are not deleted.
    </Confirm>
  </div>
</article>
{#if resolving}
  <FormModal title="Resolve" submit="Resolve" onclose={() => (resolving = false)} action={resolve}>
    <p class="muted">Choose what this entry became in your library.</p>
    <label class="field">
      <span>Search</span>
      <input bind:value={query} onchange={() => task.run(search)} placeholder="Title or name" />
    </label>
    {#if found}
      <label class="field">
        <span>Entry</span>
        <select bind:value={target}>
          {#each choices as { id, label } (id)}
            <option value={id}>{label}</option>
          {:else}
            <option value="">Nothing found</option>
          {/each}
        </select>
      </label>
    {/if}
  </FormModal>
{/if}

<style>
  .text {
    overflow-wrap: anywhere;
  }
</style>
