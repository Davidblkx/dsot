<script lang="ts">
  import { isNotable, typeName } from '../lib/albums'
  import type { AlbumSummary } from '../lib/client'
  import { plural } from '../lib/format'

  let { album }: { album: AlbumSummary } = $props()
</script>

{#if isNotable(album.primary_type)}
  <span class="badge">{typeName(album.primary_type)}</span>
{/if}
{#if album.release_count > 1}
  <span class="badge info">{plural(album.release_count, 'edition')}</span>
{/if}
