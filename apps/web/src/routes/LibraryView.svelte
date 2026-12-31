<script lang="ts">
  import ArtistForm from '../components/ArtistForm.svelte'
  import Icon from '../components/Icon.svelte'
  import Loading from '../components/Loading.svelte'
  import type { ArtistSummary } from '../lib/client'
  import { useClient } from '../lib/context'
  import { plural } from '../lib/format'
  import { Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  const client = useClient()
  const artists = new Loader(() => client.listArtists())
  let filter = $state('')
  let order = $state<'sort' | 'name'>('sort')
  let adding = $state(false)
  let view = $state(localStorage.getItem('dsot.library.view') === 'grid' ? 'grid' : 'list')

  function show(kind: 'list' | 'grid') {
    view = kind
    localStorage.setItem('dsot.library.view', kind)
  }

  function shown(all: ArtistSummary[]): ArtistSummary[] {
    const wanted = filter.trim().toLowerCase()
    const key = (artist: ArtistSummary) => (order === 'sort' && artist.sort_name) || artist.name
    return all
      .filter((artist) => `${artist.name} ${artist.sort_name ?? ''}`.toLowerCase().includes(wanted))
      .sort((a, b) => key(a).localeCompare(key(b)))
  }
</script>

<div class="row between">
  <h1>Library</h1>
  <div class="row">
    <a class="button" href="/artists/aggregate">Merge & enrich</a>
    <button class="button primary" onclick={() => (adding = true)}>Add artist</button>
  </div>
</div>
<Loading of={artists}>
  {#snippet children(all)}
    {#if all.length === 0}
      <div class="card">
        <h2>Your library is empty</h2>
        <p class="muted">
          Import a folder of music under <a href="/storage">Storage</a>, find releases in the
          <a href="/catalog">Catalog</a>, or pair another device under
          <a href="/devices">Devices</a>.
        </p>
      </div>
    {:else}
      <div class="row">
        <input class="grow" bind:value={filter} aria-label="Filter artists" placeholder="Filter" />
        <label class="row">
          <span class="muted">Sort by</span>
          <select bind:value={order} style:width="auto">
            <option value="sort">sort name</option>
            <option value="name">name</option>
          </select>
        </label>
        <div class="row" role="group" aria-label="View">
          <button
            class="button small"
            aria-pressed={view === 'list'}
            onclick={() => show('list')}
            aria-label="List"
            title="List"
          >
            <Icon name="list" />
          </button>
          <button
            class="button small"
            aria-pressed={view === 'grid'}
            onclick={() => show('grid')}
            aria-label="Grid"
            title="Grid"
          >
            <Icon name="grid" />
          </button>
        </div>
        <span class="muted">{plural(all.length, 'artist')}</span>
      </div>
      <ul class={view}>
        {#each shown(all) as artist (artist.id)}
          <li>
            <a class={view === 'grid' ? 'card' : 'item'} href="/artists/{artist.id}">
              {#if view === 'grid'}
                <strong>{artist.name}</strong>
                <span class="muted small">{plural(artist.release_count, 'release')}</span>
              {:else}
                {artist.name}
                {#if artist.disambiguation}
                  <span class="muted small">{artist.disambiguation}</span>
                {/if}
              {/if}
            </a>
          </li>
        {:else}
          <li class="muted">No artist matches “{filter}”.</li>
        {/each}
      </ul>
    {/if}
  {/snippet}
</Loading>
{#if adding}
  <ArtistForm
    onclose={() => (adding = false)}
    onsaved={(artist) => router.go(`/artists/${artist.id}`)}
  />
{/if}

<style>
  /* Goes into a line of its own on phones. */
  input.grow {
    min-width: 180px;
  }

  [aria-pressed='true'] {
    border-color: var(--color-accent);
    color: var(--color-accent);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 200px), 1fr));
    gap: var(--space-4);
  }

  .grid .card {
    height: 100%;
    gap: var(--space-1);
    color: var(--color-text-primary);
    overflow-wrap: anywhere;
  }

  .grid .card:hover {
    border-color: var(--color-accent);
  }
</style>
