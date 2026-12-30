<script lang="ts">
  import { untrack } from 'svelte'

  import type { MirrorReport } from '../lib/client'
  import { useClient } from '../lib/context'
  import { bytes, moment, plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import Loading from './Loading.svelte'

  /** `onprogress` is told when storages got new files. */
  let { onprogress }: { onprogress: () => void } = $props()
  const ACTIVE_MS = 2_000
  const IDLE_MS = 15_000

  const client = useClient()
  const mirror = new Loader(() => client.mirrorStatus())
  const mirroring = new Action()
  let report = $state.raw<MirrorReport | null>(null)
  let isActive = $derived(mirroring.busy || (mirror.value?.active ?? false))
  let completed = $derived(mirror.value?.completed)
  let shown: number | undefined

  $effect(() => {
    const timer = setInterval(() => void mirror.reload(), isActive ? ACTIVE_MS : IDLE_MS)
    return () => clearInterval(timer)
  })

  $effect(() => {
    if (shown !== undefined && completed !== shown) untrack(onprogress)
    shown = completed
  })

  const start = () =>
    mirroring.run(async () => {
      report = null
      const running = client.mirrorNow()
      void mirror.reload()
      try {
        report = await running
      } finally {
        await mirror.reload()
      }
    })
</script>

<section class="card" aria-label="Mirroring">
  <div class="row between">
    <h2>Mirroring</h2>
    {#if mirror.value && mirror.value.enabled_volumes.length > 0}
      <button class="button small" disabled={isActive} onclick={start}>
        {isActive ? 'Mirroring…' : 'Mirror now'}
      </button>
    {/if}
  </div>
  <Loading of={mirror}>
    {#snippet children(status)}
      {#if status.enabled_volumes.length === 0}
        <p class="muted">
          No storage gets a copy of every file. Choose one in the
          <a href="/settings?tab=Storage">settings</a>.
        </p>
      {:else}
        <p>
          {#if status.active}
            <span class="badge info">active</span> Copying to {status.current_volume ?? '…'}
          {:else}
            <span class="badge">idle</span> Every file goes to {status.enabled_volumes.join(', ')}
          {/if}
        </p>
        <p>
          {plural(status.completed, 'file')} copied ({bytes(status.bytes_transferred)}),
          {status.pending} pending
          <span class="muted">· last checked: {moment(status.last_run_ms)}</span>
        </p>
      {/if}
      {#if status.failed_peers.length > 0}
        <p class="muted">Not reachable: {status.failed_peers.join(', ')}</p>
      {/if}
      {#each status.errors as { item, reason }, index (index)}
        <p class="notice error">{item}: {reason}</p>
      {/each}
    {/snippet}
  </Loading>
  {#if report}
    <p class="muted" role="status">
      {report.stopped ? 'Stopped after' : 'Done:'}
      {plural(report.completed, 'file')} copied{report.skipped > 0
        ? `, ${report.skipped} not available right now`
        : ''}.
    </p>
  {/if}
  {#if mirroring.error}<p class="notice error" role="alert">{mirroring.error}</p>{/if}
</section>
