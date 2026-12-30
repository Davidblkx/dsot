<script lang="ts">
  import type { Release } from '../lib/client'
  import { useClient } from '../lib/context'
  import { Loader } from '../lib/loader.svelte'
  import Loading from './Loading.svelte'
  import TrackList from './TrackList.svelte'

  /** A release whose tracks are loaded once it is opened. */
  let { release }: { release: Release } = $props()
  const client = useClient()
  let open = $state(false)
  const details = new Loader(async () => (open ? await client.getRelease(release.id) : null))
  let facts = $derived([release.release_date, release.format, release.label].filter(Boolean))
</script>

<details class="card" bind:open>
  <summary class="row">
    <span class="grow">
      <strong>{release.title}</strong>
      <span class="muted small">{facts.join(' · ')}</span>
    </span>
    <a href="/releases/{release.id}">Details</a>
  </summary>
  {#if open}
    <Loading of={details}>
      {#snippet children(loaded)}
        {#if loaded}<TrackList tracks={loaded.tracks} />{/if}
      {/snippet}
    </Loading>
  {/if}
</details>

<style>
  summary {
    cursor: pointer;
  }

  summary::before {
    content: '▸';
    color: var(--color-text-secondary);
  }

  details[open] > summary::before {
    content: '▾';
  }
</style>
