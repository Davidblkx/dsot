<script lang="ts">
  import ArtistEnrichModal from '../components/ArtistEnrichModal.svelte'
  import Loading from '../components/Loading.svelte'
  import MergeArtistsModal from '../components/MergeArtistsModal.svelte'
  import type { ArtistSummary, Id, MergeArtistsReport } from '../lib/client'
  import { useClient } from '../lib/context'
  import { plural } from '../lib/format'
  import { Loader } from '../lib/loader.svelte'

  /** More would only be slow; the filter finds the others. */
  const MAX_SHOWN = 100

  const client = useClient()
  const groups = new Loader(() => client.duplicateArtistGroups())
  const artists = new Loader(() => client.listArtists())
  let filter = $state('')
  let selected = $state.raw<ArtistSummary[]>([])
  let merging = $state.raw<ArtistSummary[] | null>(null)
  let enriching = $state<Id | null>(null)
  let merged = $state.raw<MergeArtistsReport | null>(null)

  const isSelected = (id: Id) => selected.some((artist) => artist.id === id)
  const reload = () => Promise.all([groups.reload(), artists.reload()])

  function matching(all: ArtistSummary[]): ArtistSummary[] {
    const wanted = filter.trim().toLowerCase()
    return all.filter(({ name, sort_name }) =>
      `${name} ${sort_name ?? ''}`.toLowerCase().includes(wanted),
    )
  }

  function toggle(artist: ArtistSummary) {
    selected = isSelected(artist.id)
      ? selected.filter(({ id }) => id !== artist.id)
      : [...selected, artist]
  }

  function onmerged(report: MergeArtistsReport) {
    merged = report
    merging = null
    selected = []
    void reload()
  }
</script>

<div>
  <h1>Merge & enrich artists</h1>
  <p class="muted"><a href="/">Back to the library</a></p>
</div>
{#if merged}
  <p class="notice success" role="status">
    Merged {plural(merged.merged_count, 'artist')} into
    <a href="/artists/{merged.target.id}">{merged.target.name}</a>:
    {plural(merged.release_groups_moved, 'album')} and
    {plural(merged.recordings_moved, 'recording')} moved,
    {plural(merged.aliases_added, 'alias', 'aliases')} added.
  </p>
{/if}

<section class="stack tight" aria-label="Suggested duplicates">
  <h2>Suggested duplicates</h2>
  <Loading of={groups}>
    {#snippet children(all)}
      <ul class="list">
        {#each all as group (group.key)}
          <li>
            <span class="grow">
              {group.artists
                .map((artist) => `${artist.name} (${plural(artist.release_count, 'release')})`)
                .join(' + ')}
            </span>
            <button class="button small" onclick={() => (merging = group.artists)}>
              Review & merge
            </button>
          </li>
        {:else}
          <li class="muted">No artists look like the same one.</li>
        {/each}
      </ul>
    {/snippet}
  </Loading>
</section>

<section class="stack tight" aria-label="All artists">
  <h2>All artists</h2>
  <div class="row">
    <input class="grow" bind:value={filter} aria-label="Filter artists" placeholder="Filter" />
    <button
      class="button primary"
      disabled={selected.length < 2}
      onclick={() => (merging = selected)}
    >
      Merge {selected.length} selected
    </button>
  </div>
  {#if selected.length > 0}
    <div class="row">
      <span class="muted">Selected</span>
      {#each selected as artist (artist.id)}
        <button
          class="button small"
          onclick={() => toggle(artist)}
          aria-label="Unselect {artist.name}"
        >
          {artist.name} ×
        </button>
      {/each}
    </div>
  {/if}
  <Loading of={artists}>
    {#snippet children(all)}
      {const found = $derived(matching(all))}
      <ul class="list">
        {#each found.slice(0, MAX_SHOWN) as artist (artist.id)}
          <li>
            <label class="row grow">
              <input
                type="checkbox"
                checked={isSelected(artist.id)}
                onchange={() => toggle(artist)}
                aria-label="Select {artist.name}"
              />
              <span>{artist.name}</span>
              {#if artist.disambiguation}
                <span class="muted small">{artist.disambiguation}</span>
              {/if}
            </label>
            <span class="muted small">{plural(artist.release_count, 'release')}</span>
            <button
              class="button small"
              onclick={() => (enriching = artist.id)}
              aria-label="Enrich {artist.name}"
            >
              Enrich
            </button>
          </li>
        {:else}
          <li class="muted">There are no such artists.</li>
        {/each}
      </ul>
      {#if found.length > MAX_SHOWN}
        <p class="muted">
          {found.length - MAX_SHOWN} more are not shown. Use the filter to find them.
        </p>
      {/if}
    {/snippet}
  </Loading>
</section>

{#if merging}
  <MergeArtistsModal artists={merging} onclose={() => (merging = null)} {onmerged} />
{/if}
{#if enriching}
  <ArtistEnrichModal id={enriching} onclose={() => (enriching = null)} onsaved={reload} />
{/if}
