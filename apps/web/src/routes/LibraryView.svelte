<script lang="ts">
  import type { Component } from 'svelte'

  import AlbumsTab from '../components/library/AlbumsTab.svelte'
  import ArtistsTab from '../components/library/ArtistsTab.svelte'
  import ComposersTab from '../components/library/ComposersTab.svelte'

  const TABS: [string, string, Component][] = [
    ['artists', 'Artists', ArtistsTab],
    ['albums', 'Albums', AlbumsTab],
    ['composers', 'Composers', ComposersTab],
  ]
  let tab = $state(localStorage.getItem('dsot.library.tab') ?? 'artists')
  let Tab = $derived(TABS.find(([name]) => name === tab)?.[2] ?? ArtistsTab)

  function choose(name: string) {
    tab = name
    localStorage.setItem('dsot.library.tab', name)
  }
</script>

<h1>Library</h1>
<div class="tabs" role="tablist" aria-label="Show">
  {#each TABS as [name, label, content] (name)}
    <button role="tab" type="button" aria-selected={Tab === content} onclick={() => choose(name)}>
      {label}
    </button>
  {/each}
</div>
<Tab />
