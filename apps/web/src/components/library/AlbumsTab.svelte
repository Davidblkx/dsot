<script lang="ts">
  import { albumLink, byTitle, byYear, newestFirst } from '../../lib/albums'
  import type { AlbumSummary } from '../../lib/client'
  import { useClient } from '../../lib/context'
  import { Loader } from '../../lib/loader.svelte'
  import AlbumBadges from '../AlbumBadges.svelte'
  import Collection, { type Order } from '../Collection.svelte'
  import Loading from '../Loading.svelte'
  import EmptyLibrary from './EmptyLibrary.svelte'

  const client = useClient()
  const albums = new Loader(() => client.listAlbums())
  const ORDERS: Order<AlbumSummary>[] = [
    { name: 'title', compare: byTitle },
    { name: 'year', compare: byYear },
    { name: 'recently added', compare: newestFirst },
  ]
  const by = (album: AlbumSummary) => album.artist_name || 'Unknown artist'
  const facts = (album: AlbumSummary) =>
    [by(album), album.effective_year].filter(Boolean).join(' · ')
</script>

<Loading of={albums}>
  {#snippet children(all)}
    {#if all.length === 0}
      <EmptyLibrary title="There are no albums yet" />
    {:else}
      <Collection
        items={all}
        noun="album"
        orders={ORDERS}
        text={(album) => `${album.title} ${album.artist_name} ${album.effective_year ?? ''}`}
        href={albumLink}
      >
        {#snippet line(album)}
          <span>{album.title} <span class="muted small">{facts(album)}</span></span>
          <AlbumBadges {album} />
        {/snippet}
        {#snippet card(album)}
          <strong>{album.title}</strong>
          <span class="muted small">{facts(album)}</span>
          <span class="row"><AlbumBadges {album} /></span>
        {/snippet}
      </Collection>
    {/if}
  {/snippet}
</Loading>
