<script lang="ts">
  import { useClient } from '../lib/context'
  import type { OrganizeReport } from '../lib/client'
  import { plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import Loading from './Loading.svelte'
  import Modal from './Modal.svelte'

  let { volume, onclose }: { volume: string; onclose: () => void } = $props()
  const client = useClient()
  const plan = new Loader(() => client.storageOrganize({ volume, dry_run: true }))
  const applying = new Action()
  let writeTags = $state(false)
  let result = $state.raw<OrganizeReport | null>(null)

  const apply = () =>
    applying.run(async () => {
      const request = { volume, dry_run: false, write_tags: writeTags }
      result = await client.storageOrganize(request)
    })
</script>

<Modal title="Organize {volume}" {onclose}>
  {#if result}
    <p class="notice success" role="status">
      Moved {plural(result.moved, 'file')}.
      {#if result.tags}Wrote tags into {plural(result.tags.updated, 'file')}.{/if}
    </p>
    {#each [...result.errors, ...(result.tags?.errors ?? [])] as { item, reason }, index (index)}
      <p class="muted">{item}: {reason}</p>
    {/each}
  {:else}
    <Loading of={plan}>
      {#snippet children({ planned, unchanged, errors })}
        <p>
          {planned.length === 0
            ? 'Every file is where it belongs.'
            : `${plural(planned.length, 'file')} would be renamed after your library.`}
          <span class="muted">{unchanged} unchanged</span>
        </p>
        {#if planned.length > 0}
          <ul class="list" aria-label="Planned changes">
            {#each planned as move (move.from)}
              <li class="mono">
                <span class="muted">{move.from}</span>
                <span>→ {move.to}</span>
              </li>
            {/each}
          </ul>
        {/if}
        {#each errors as { item, reason } (item)}
          <p class="muted">{item}: {reason}</p>
        {/each}
        <label class="check">
          <input type="checkbox" bind:checked={writeTags} />
          <span>Also write the library’s metadata into the files</span>
        </label>
        <button
          class="button primary"
          disabled={applying.busy || (planned.length === 0 && !writeTags)}
          onclick={apply}
        >
          {applying.busy ? 'Applying…' : 'Apply changes'}
        </button>
      {/snippet}
    </Loading>
    {#if applying.error}<p class="notice error" role="alert">{applying.error}</p>{/if}
  {/if}
</Modal>

<style>
  .list {
    max-height: 45dvh;
    overflow: auto;
  }

  li span {
    flex-basis: 100%;
  }
</style>
