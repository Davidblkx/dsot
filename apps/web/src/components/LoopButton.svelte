<script lang="ts">
  import type { LoopMode } from '../lib/client'
  import { Action } from '../lib/loader.svelte'
  import { player } from '../lib/stores/player.svelte'
  import Icon from './Icon.svelte'

  /** Goes through the ways to repeat the queue. */
  let { mode }: { mode: LoopMode } = $props()
  const change = new Action()
  const LABELS: Record<LoopMode, string> = {
    off: 'Loop: off',
    queue: 'Loop: the queue',
    track: 'Loop: this track',
  }
  let label = $derived(LABELS[mode] ?? LABELS.off)
</script>

<button
  class={['button plain', { on: mode !== 'off' }]}
  onclick={() => change.run(() => player.toggleLoop())}
  disabled={change.busy}
  aria-label={label}
  title={change.error ?? label}
>
  <Icon name="loop" />
  {#if mode === 'track'}<span class="one" aria-hidden="true">1</span>{/if}
</button>

<style>
  .button {
    position: relative;
    padding: var(--space-2);
  }

  .on {
    color: var(--color-accent);
  }

  .one {
    position: absolute;
    top: 0;
    right: 0;
    font-size: var(--font-size-xs);
    font-weight: 700;
  }
</style>
