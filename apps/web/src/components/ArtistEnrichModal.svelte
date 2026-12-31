<script lang="ts">
  import type {
    ArtistDetails,
    CatalogArtistDetails,
    CatalogArtistSearchReport,
    CatalogArtistSummary,
    EnrichArtistRequest,
    Id,
  } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional, providerName } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import Loading from './Loading.svelte'
  import Modal from './Modal.svelte'

  interface Props {
    id: Id
    onclose: () => void
    onsaved: () => unknown
  }
  let { id, onclose, onsaved }: Props = $props()
  type Field = 'name' | 'sort_name' | 'disambiguation' | 'mbid'
  const FIELDS: [Field, string][] = [
    ['name', 'Name'],
    ['sort_name', 'Sort name'],
    ['disambiguation', 'Disambiguation'],
    ['mbid', 'MusicBrainz id'],
  ]

  const client = useClient()
  const providers = new Loader(() => client.catalogProviders())
  const working = new Action()
  let query = $state('')
  let provider = $state('')
  let report = $state.raw<CatalogArtistSearchReport | null>(null)
  let found = $state.raw<CatalogArtistDetails | null>(null)
  let chosen = $state<Record<string, boolean>>({})
  const artist = new Loader(async () => {
    const artist = await client.getArtist(id)
    query = artist.name
    void search()
    return artist
  })

  function search() {
    found = null
    return working.run(async () => {
      report = await client.searchCatalogArtists(query, optional(provider))
    })
  }

  const pick = (artist: ArtistDetails, hit: CatalogArtistSummary) =>
    working.run(async () => {
      const details = await client.lookupCatalogArtist(hit.provider, hit.external_id)
      const empty = FIELDS.map(([field]) => [field, !artist[field]])
      chosen = {
        ...Object.fromEntries(empty),
        aliases: artist.aliases.length === 0,
        source: true,
      }
      found = details
    })

  /** Names that the artist does not have yet. */
  function newAliases(artist: ArtistDetails, found: CatalogArtistDetails): string[] {
    const known = new Set([artist.name, ...artist.aliases.map((a) => a.name)].map(folded))
    return [found.name, ...found.aliases].filter((name) => !known.has(folded(name)))
  }

  function folded(name: string): string {
    return name.trim().toLowerCase()
  }

  function apply(artist: ArtistDetails, found: CatalogArtistDetails) {
    const request: EnrichArtistRequest = {}
    for (const [field] of FIELDS) {
      const value = found[field]
      if (chosen[field] && value && value !== artist[field]) request[field] = value
    }
    if (chosen.aliases) request.add_aliases = newAliases(artist, found)
    if (chosen.source) {
      request.external_id = { provider: found.provider, external_id: found.external_id }
    }
    return working.run(async () => {
      await client.enrichArtist(id, request)
      await onsaved()
      onclose()
    })
  }
</script>

<Modal title="Enrich from catalog" {onclose}>
  <Loading of={artist}>
    {#snippet children(artist)}
      <form
        class="row"
        onsubmit={(event) => {
          event.preventDefault()
          void search()
        }}
      >
        <input class="grow" bind:value={query} required aria-label="Artist to look for" />
        <select bind:value={provider} aria-label="Catalog" style:width="auto">
          <option value="">All catalogs</option>
          {#each providers.value ?? [] as { name, available } (name)}
            <option value={name} disabled={!available}>{providerName(name)}</option>
          {/each}
        </select>
        <button class="button" disabled={working.busy}>Search</button>
      </form>
      {#if working.error}<p class="notice error" role="alert">{working.error}</p>{/if}
      {#if found}
        {const details = $derived(found)}
        {const aliases = $derived(newAliases(artist, details))}
        <p class="muted">
          Ticked values are taken from {providerName(details.provider)}. Those that would replace
          something are not ticked.
        </p>
        <ul class="list">
          {#each FIELDS as [field, label] (field)}
            {#if details[field] && details[field] !== artist[field]}
              <li>
                <label class="check">
                  <input type="checkbox" bind:checked={chosen[field]} aria-label={label} />
                  <span>
                    <strong>{label}</strong>: {details[field]}
                    <span class="muted small">
                      {artist[field] ? `replaces ${artist[field]}` : 'is empty now'}
                    </span>
                  </span>
                </label>
              </li>
            {/if}
          {/each}
          {#if aliases.length > 0}
            <li>
              <label class="check">
                <input type="checkbox" bind:checked={chosen.aliases} aria-label="Aliases" />
                <span>
                  <strong>Aliases</strong>: {aliases.join(', ')}
                  <span class="muted small">are added</span>
                </span>
              </label>
            </li>
          {/if}
          <li>
            <label class="check">
              <input type="checkbox" bind:checked={chosen.source} aria-label="Catalog id" />
              <span><strong>Catalog id</strong>: {details.provider}:{details.external_id}</span>
            </label>
          </li>
        </ul>
        <div class="row">
          <button
            class="button primary"
            disabled={working.busy}
            onclick={() => apply(artist, details)}
          >
            Apply
          </button>
          <button class="button" onclick={() => (found = null)}>Back to the results</button>
        </div>
      {:else if report}
        {#each report.errors as { provider, message } (provider)}
          <p class="notice warning">{providerName(provider)} did not answer: {message}</p>
        {/each}
        <ul class="list">
          {#each report.results as hit (`${hit.provider}:${hit.external_id}`)}
            <li>
              <span class="grow">
                {hit.name}
                {#if hit.disambiguation}
                  <span class="muted small">{hit.disambiguation}</span>
                {/if}
              </span>
              <span class="badge">{providerName(hit.provider)}</span>
              <button
                class="button small"
                disabled={working.busy}
                onclick={() => pick(artist, hit)}
                aria-label="Choose {hit.name} from {providerName(hit.provider)}"
              >
                Choose
              </button>
            </li>
          {:else}
            <li class="muted">No catalog knows this artist.</li>
          {/each}
        </ul>
      {:else if working.busy}
        <p class="muted" role="status">Searching…</p>
      {/if}
    {/snippet}
  </Loading>
</Modal>
