<script lang="ts">
  import ArtistForm from '../components/ArtistForm.svelte'
  import Loading from '../components/Loading.svelte'
  import type { Artist } from '../lib/client'
  import { useClient } from '../lib/context'
  import { plural } from '../lib/format'
  import { Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  const client = useClient()
  const artists = new Loader(() => client.listArtists())
  let filter = $state('')
  let order = $state<'sort' | 'name'>('sort')
  let adding = $state(false)

  function shown(all: Artist[]): Artist[] {
    const wanted = filter.trim().toLowerCase()
    const key = (artist: Artist) => (order === 'sort' && artist.sort_name) || artist.name
    return all
      .filter((artist) => `${artist.name} ${artist.sort_name ?? ''}`.toLowerCase().includes(wanted))
      .sort((a, b) => key(a).localeCompare(key(b)))
  }
</script>

<div class="row between">
  <h1>Library</h1>
  <button class="button primary" onclick={() => (adding = true)}>Add artist</button>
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
        <span class="muted">{plural(all.length, 'artist')}</span>
      </div>
      <ul class="list">
        {#each shown(all) as artist (artist.id)}
          <li>
            <a class="item" href="/artists/{artist.id}">
              {artist.name}
              {#if artist.disambiguation}
                <span class="muted small">{artist.disambiguation}</span>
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
