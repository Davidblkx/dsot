<script lang="ts">
  import type { ComposerSummary } from '../../lib/client'
  import { useClient } from '../../lib/context'
  import { plural } from '../../lib/format'
  import { Loader } from '../../lib/loader.svelte'
  import { router } from '../../lib/stores/router.svelte'
  import Collection, { type Order } from '../Collection.svelte'
  import ComposerForm from '../ComposerForm.svelte'
  import Loading from '../Loading.svelte'

  const client = useClient()
  const composers = new Loader(() => client.listComposers())
  let adding = $state(false)
  const sortName = (composer: ComposerSummary) => composer.sort_name || composer.name
  const ORDERS: Order<ComposerSummary>[] = [
    { name: 'sort name', compare: (a, b) => sortName(a).localeCompare(sortName(b)) },
    { name: 'name', compare: (a, b) => a.name.localeCompare(b.name) },
    { name: 'albums', compare: (a, b) => b.album_count - a.album_count },
  ]
</script>

<div class="row">
  <button class="button primary" onclick={() => (adding = true)}>Add composer</button>
</div>
<Loading of={composers}>
  {#snippet children(all)}
    {#if all.length === 0}
      <div class="card">
        <h2>There are no composers yet</h2>
        <p class="muted">
          Add those of your classical music here, and choose them for an album with its “Edit album”
          button.
        </p>
      </div>
    {:else}
      <Collection
        items={all}
        noun="composer"
        orders={ORDERS}
        text={(composer) => `${composer.name} ${composer.sort_name ?? ''}`}
        href={(composer) => `/composers/${composer.id}`}
      >
        {#snippet line(composer)}
          {composer.name}
          <span class="muted small">
            {[composer.disambiguation, plural(composer.album_count, 'album')]
              .filter(Boolean)
              .join(' · ')}
          </span>
        {/snippet}
        {#snippet card(composer)}
          <strong>{composer.name}</strong>
          <span class="muted small">{plural(composer.album_count, 'album')}</span>
        {/snippet}
      </Collection>
    {/if}
  {/snippet}
</Loading>
{#if adding}
  <ComposerForm
    onclose={() => (adding = false)}
    onsaved={(composer) => router.go(`/composers/${composer.id}`)}
  />
{/if}
