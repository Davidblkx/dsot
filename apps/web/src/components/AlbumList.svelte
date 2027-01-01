<script lang="ts">
  import { albumLink } from '../lib/albums'
  import type { AlbumSummary } from '../lib/client'
  import AlbumBadges from './AlbumBadges.svelte'

  interface Props {
    title: string
    albums: AlbumSummary[]
    /** Say who the albums are by. */
    artists?: boolean
  }
  let { title, albums, artists = false }: Props = $props()
</script>

{#if albums.length > 0}
  <section class="stack tight" aria-label={title}>
    <h2>{title}</h2>
    <ul class="list">
      {#each albums as album (album.id)}
        <li>
          <a class="item" href={albumLink(album)}>
            <span class="muted year">{album.effective_year ?? '–'}</span>
            <span>
              {album.title}
              {#if artists}
                <span class="muted small">{album.artist_name || 'Unknown artist'}</span>
              {/if}
            </span>
            <AlbumBadges {album} />
          </a>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .year {
    min-width: 2.5em;
    font-variant-numeric: tabular-nums;
  }
</style>
