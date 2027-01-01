<script lang="ts">
  import { isNotable, typeName } from '../lib/albums'
  import type { Artist, Composer, ReleaseGroup } from '../lib/client'

  interface Props {
    album: ReleaseGroup
    composers: Composer[]
    contributors: Artist[]
  }
  /** What is known about an album, whichever edition is shown. */
  let { album, composers, contributors }: Props = $props()
  let rows = $derived([
    { name: 'Composed by', path: '/composers', people: composers },
    { name: 'With', path: '/artists', people: contributors },
  ])
  let hasFacts = $derived(
    album.first_release_year !== null ||
      isNotable(album.primary_type) ||
      rows.some(({ people }) => people.length > 0),
  )
</script>

{#if hasFacts}
  <p class="row">
    {#if album.first_release_year !== null}
      <span class="muted">First released in {album.first_release_year}</span>
    {/if}
    {#if isNotable(album.primary_type)}
      <span class="badge">{typeName(album.primary_type)}</span>
    {/if}
    {#each rows as { name, path, people } (name)}
      {#if people.length > 0}
        <span class="muted">{name}</span>
        {#each people as person (person.id)}<a href="{path}/{person.id}">{person.name}</a>{/each}
      {/if}
    {/each}
  </p>
{/if}
