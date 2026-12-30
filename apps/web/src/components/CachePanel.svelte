<script lang="ts">
  import type { PruneReport } from '../lib/client'
  import { useClient } from '../lib/context'
  import { bytes, plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import Loading from './Loading.svelte'

  const client = useClient()
  const cache = new Loader(() => client.cacheStats())
  const pruning = new Action()
  let report = $state.raw<PruneReport | null>(null)

  const prune = () =>
    pruning.run(async () => {
      report = await client.cachePrune()
      await cache.reload()
    })
</script>

<section class="card" aria-label="Downloads">
  <div class="row between">
    <h2>Downloads from other devices</h2>
    <button class="button small" disabled={pruning.busy} onclick={prune}>Free space</button>
  </div>
  <Loading of={cache}>
    {#snippet children(status)}
      <p>
        {bytes(status.bytes)} of {bytes(status.max_bytes)} in {plural(status.files, 'file')},
        <span class="muted">{bytes(status.pinned_bytes)} of it kept offline</span>
      </p>
      <progress value={status.bytes} max={Math.max(status.max_bytes, 1)} aria-label="Space used"
      ></progress>
    {/snippet}
  </Loading>
  {#if report}
    <p class="muted" role="status">
      Removed {plural(report.evicted, 'file')}, {bytes(report.freed_bytes)}.
    </p>
  {/if}
  {#if pruning.error}<p class="notice error" role="alert">{pruning.error}</p>{/if}
</section>

<style>
  progress {
    width: 100%;
    height: 6px;
    accent-color: var(--color-accent);
  }
</style>
