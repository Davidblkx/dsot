<script lang="ts">
  import { player } from '../lib/stores/player.svelte'
  import Icon from './Icon.svelte'

  interface Props {
    recording: string
    /** Only this file of the recording. */
    asset?: string
    title: string
    /** Else a queue with only this recording is started. */
    onplay?: () => void
  }
  let {
    recording,
    asset,
    title,
    onplay = () => player.start({ recordings: [recording] }, title),
  }: Props = $props()
  let isCurrent = $derived(player.isCurrent(recording, asset))
  let isPlaying = $derived(isCurrent && player.snapshot.status !== 'paused')
</script>

<button
  class="button plain"
  aria-label="{isPlaying ? 'Pause' : 'Play'} {title}"
  title={isPlaying ? 'Pause' : 'Play'}
  disabled={isCurrent && player.snapshot.status === 'fetching'}
  onclick={() => (isCurrent ? player.togglePlayPause() : onplay())}
>
  <Icon name={isPlaying ? 'pause' : 'play'} />
</button>

<style>
  .button {
    min-height: 32px;
    padding: var(--space-1);
    color: var(--color-accent);
  }
</style>
