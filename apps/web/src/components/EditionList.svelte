<script lang="ts">
  import { editionName } from '../lib/albums'
  import type { Release, ReleaseGroup } from '../lib/client'
  import { useClient } from '../lib/context'
  import { Action } from '../lib/loader.svelte'

  interface Props {
    album: ReleaseGroup
    editions: Release[]
    /** The id of the one that is shown. */
    current: string
    onchange: () => unknown
  }
  let { album, editions, current, onchange }: Props = $props()
  const client = useClient()
  const setting = new Action()

  const setDefault = (id: string | null) =>
    setting.run(async () => {
      await client.updateReleaseGroup(album.id, { default_release_id: id })
      await onchange()
    })
</script>

<section class="stack tight" aria-label="Editions">
  <h2><a href="/albums/{album.id}">Editions ({editions.length})</a></h2>
  <ul class="list">
    {#each editions as edition (edition.id)}
      {const name = $derived(editionName(edition))}
      {const isCurrent = $derived(edition.id === current)}
      <li class={{ current: isCurrent }}>
        <a class="grow" href="/releases/{edition.id}" aria-current={isCurrent ? 'page' : undefined}>
          {name}
          {#if name !== edition.title}<span class="muted small">{edition.title}</span>{/if}
        </a>
        {#if edition.derived_from_release_id !== null}
          <span class="badge info">Virtual</span>
        {/if}
        {#if edition.id === album.default_release_id}
          <span class="badge success">Default</span>
          <button
            class="button plain small"
            disabled={setting.busy}
            onclick={() => setDefault(null)}
          >
            Clear default
          </button>
        {:else}
          <button
            class="button small"
            disabled={setting.busy}
            aria-label="Set {name} as default"
            onclick={() => setDefault(edition.id)}
          >
            Set as default
          </button>
        {/if}
      </li>
    {/each}
  </ul>
  {#if setting.error}<p class="notice error" role="alert">{setting.error}</p>{/if}
</section>

<style>
  a.grow {
    min-width: 180px;
    color: var(--color-text-primary);
  }

  h2 a {
    color: inherit;
  }

  .current {
    background: var(--color-surface-elevated);
  }

  .current a {
    font-weight: 600;
  }
</style>
