<script lang="ts">
  import Loading from '../components/Loading.svelte'
  import type { CatalogHit, CatalogSearchReport, ImportedRelease } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional, plural, providerName } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  const client = useClient()
  const providers = new Loader(() => client.catalogProviders())
  const searching = new Action()
  const importing = new Action()
  let query = $state({ q: router.query('q'), artist: router.query('artist'), provider: '' })
  let report = $state.raw<CatalogSearchReport | null>(null)
  let imported = $state.raw<Record<string, ImportedRelease>>({})
  let current = $state<string | null>(null)

  const refOf = (hit: CatalogHit) => `${hit.provider}:${hit.external_id}`

  async function search(event: SubmitEvent) {
    event.preventDefault()
    await searching.run(async () => {
      report = await client.catalogSearch({
        q: query.q,
        artist: optional(query.artist),
        provider: optional(query.provider),
      })
    })
  }

  async function add(ref: string) {
    current = ref
    await importing.run(async () => {
      imported = { ...imported, [ref]: await client.catalogImport(ref) }
    })
  }
</script>

<h1>Catalog</h1>
<Loading of={providers}>
  {#snippet children(all)}
    <form class="card" onsubmit={search}>
      <div class="fields">
        <label class="field">
          <span>Release</span><input bind:value={query.q} required placeholder="Title" />
        </label>
        <label class="field">
          <span>Artist</span><input bind:value={query.artist} placeholder="Any" />
        </label>
        <label class="field">
          <span>Catalog</span>
          <select bind:value={query.provider}>
            <option value="">All</option>
            {#each all as { name, available } (name)}
              <option value={name} disabled={!available}>{providerName(name)}</option>
            {/each}
          </select>
        </label>
      </div>
      <div class="row">
        <button class="button primary" disabled={searching.busy}>
          {searching.busy ? 'Searching…' : 'Search'}
        </button>
        {#each all.filter((provider) => !provider.available) as { name, reason } (name)}
          <span class="muted small">
            {providerName(name)} is not used: {reason}. <a href="/settings">Settings</a>
          </span>
        {/each}
      </div>
    </form>
  {/snippet}
</Loading>
{#if searching.error}<p class="notice error" role="alert">{searching.error}</p>{/if}
{#if report}
  {#each report.problems as { provider, message } (provider)}
    <p class="notice warning">{providerName(provider)} did not answer: {message}</p>
  {/each}
  <ul class="cards">
    {#each report.results as hit (refOf(hit))}
      {const ref = $derived(refOf(hit))}
      {const done = $derived(imported[ref])}
      <li class="card">
        <div class="row between">
          <span class="badge info">{providerName(hit.provider)}</span>
          <span class="muted small">
            {[hit.release_date, hit.track_count === null ? null : plural(hit.track_count, 'track')]
              .filter(Boolean)
              .join(' · ')}
          </span>
        </div>
        <div>
          <h2>{hit.title}</h2>
          <p class="muted">{hit.artist ?? 'Unknown artist'}</p>
        </div>
        {#if done}
          <p class="row">
            <span class="badge success">Imported</span>
            <a href="/releases/{done.release.id}">Show in library</a>
          </p>
        {:else}
          <button
            class="button"
            aria-label="Import {hit.title} from {providerName(hit.provider)}"
            disabled={importing.busy}
            onclick={() => add(ref)}
          >
            {importing.busy && current === ref ? 'Importing…' : 'Import'}
          </button>
        {/if}
        {#if importing.error && current === ref}
          <p class="notice error" role="alert">{importing.error}</p>
        {/if}
      </li>
    {:else}
      <li class="muted">No release found.</li>
    {/each}
  </ul>
{/if}
