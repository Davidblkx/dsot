<script lang="ts">
  import type { ArtistSummary } from '../../lib/client'
  import { useClient } from '../../lib/context'
  import { plural } from '../../lib/format'
  import { Loader } from '../../lib/loader.svelte'
  import { router } from '../../lib/stores/router.svelte'
  import ArtistForm from '../ArtistForm.svelte'
  import Collection, { type Order } from '../Collection.svelte'
  import Loading from '../Loading.svelte'
  import EmptyLibrary from './EmptyLibrary.svelte'

  const client = useClient()
  const artists = new Loader(() => client.listArtists())
  let adding = $state(false)
  const sortName = (artist: ArtistSummary) => artist.sort_name || artist.name
  const ORDERS: Order<ArtistSummary>[] = [
    { name: 'sort name', compare: (a, b) => sortName(a).localeCompare(sortName(b)) },
    { name: 'name', compare: (a, b) => a.name.localeCompare(b.name) },
  ]
</script>

<div class="row">
  <button class="button primary" onclick={() => (adding = true)}>Add artist</button>
  <a class="button" href="/artists/aggregate">Merge & enrich</a>
</div>
<Loading of={artists}>
  {#snippet children(all)}
    {#if all.length === 0}
      <EmptyLibrary title="Your library is empty" />
    {:else}
      <Collection
        items={all}
        noun="artist"
        orders={ORDERS}
        text={(artist) => `${artist.name} ${artist.sort_name ?? ''}`}
        href={(artist) => `/artists/${artist.id}`}
      >
        {#snippet line(artist)}
          {artist.name}
          {#if artist.disambiguation}
            <span class="muted small">{artist.disambiguation}</span>
          {/if}
        {/snippet}
        {#snippet card(artist)}
          <strong>{artist.name}</strong>
          <span class="muted small">{plural(artist.release_count, 'release')}</span>
        {/snippet}
      </Collection>
    {/if}
  {/snippet}
</Loading>
{#if adding}
  <ArtistForm
    onclose={() => (adding = false)}
    onsaved={(artist) => router.go(`/artists/${artist.id}`)}
  />
{/if}
