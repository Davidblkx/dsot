<script lang="ts">
  import { duration, elapsed } from '../lib/format'
  import { player } from '../lib/stores/player.svelte'
  import Icon from './Icon.svelte'
  import LoopButton from './LoopButton.svelte'

  let now = $derived(player.snapshot)
  let track = $derived(now.track)
  let isFetching = $derived(now.status === 'fetching')
  let isSeekable = $derived(
    (now.status === 'playing' || now.status === 'paused') && now.duration_ms !== null,
  )
  /** Where the slider is while it is dragged. */
  let dragged = $state<number | null>(null)
  let position = $derived(dragged ?? now.position_ms)

  async function seek(target: number) {
    await player.seek(target)
    dragged = null
  }
</script>

<section aria-label="Player">
  <div class="track">
    {#if track?.recording_id}
      <a class="title" href="/recordings/{track.recording_id}">{track.title}</a>
    {:else}
      <span class="title">{track?.title}</span>
    {/if}
    <span class="muted small">
      {track?.artist}
      {#if track?.release_id}
        {track.artist ? '· ' : ''}<a href="/releases/{track.release_id}">{track.release_title}</a>
      {/if}
    </span>
  </div>
  <div class="controls">
    <button
      class="button plain"
      onclick={player.previous}
      disabled={player.queue === null}
      aria-label="Previous"
      title="Previous track"
    >
      <Icon name="previous" />
    </button>
    <button
      class="button plain"
      onclick={() => player.togglePlayPause()}
      disabled={isFetching}
      aria-label={now.status === 'playing' ? 'Pause' : 'Play'}
      title={now.status === 'playing' ? 'Pause' : 'Play'}
    >
      <Icon name={now.status === 'playing' ? 'pause' : 'play'} />
    </button>
    <button
      class="button plain"
      onclick={player.next}
      disabled={player.queue === null}
      aria-label="Next"
      title="Next track"
    >
      <Icon name="next" />
    </button>
    <button
      class="button plain"
      onclick={() => player.stop()}
      aria-label="Stop"
      title="Stop and close the player"
    >
      <Icon name="stop" />
    </button>
  </div>
  <div class="position">
    <span class="time">{elapsed(position)}</span>
    <input
      type="range"
      min="0"
      max={now.duration_ms ?? 0}
      step="1000"
      value={position}
      disabled={!isSeekable}
      aria-label="Position"
      aria-valuetext="{elapsed(position)} of {duration(now.duration_ms)}"
      oninput={(event) => (dragged = event.currentTarget.valueAsNumber)}
      onchange={(event) => seek(event.currentTarget.valueAsNumber)}
    />
    <span class="time">{duration(now.duration_ms)}</span>
  </div>
  <div class="queue">
    {#if player.queue}<LoopButton mode={player.queue.loop_mode} />{/if}
    <a class="button plain" href="/queues" aria-label="Queue" title="Queue">
      <Icon name="queue" />
    </a>
  </div>
  <div class="volume">
    <button
      class="button plain"
      onclick={() => player.toggleMute()}
      aria-label="Mute"
      aria-pressed={now.muted}
      title={now.muted ? 'Unmute' : 'Mute'}
    >
      <Icon name={now.muted ? 'muted' : 'volume'} />
    </button>
    <input
      type="range"
      min="0"
      max="1"
      step="0.01"
      value={now.volume}
      aria-label="Volume"
      aria-valuetext="{Math.round(now.volume * 100)} %"
      oninput={(event) => player.setVolume(event.currentTarget.valueAsNumber)}
    />
  </div>
  {#if now.error}
    <p class="message error" role="alert">{now.error}</p>
  {:else if isFetching}
    <p class="message muted" role="status">Fetching the file…</p>
  {/if}
</section>

<style>
  section {
    position: sticky;
    bottom: var(--bottom, 0);
    z-index: 2;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 2fr) auto auto;
    align-items: center;
    gap: var(--space-1) var(--space-4);
    padding: var(--space-2) var(--space-6);
    background: var(--color-surface);
    border-top: 1px solid var(--color-border);
  }

  .track {
    display: grid;
  }

  .track > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title {
    color: var(--color-text-primary);
    font-weight: 550;
  }

  .controls,
  .position,
  .queue,
  .volume {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .button {
    padding: var(--space-2);
  }

  .position input {
    flex: 1;
  }

  .volume input {
    width: 96px;
  }

  .time {
    min-width: 2.8em;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .time:last-child {
    text-align: left;
  }

  .message {
    grid-column: 1 / -1;
    font-size: var(--font-size-xs);
  }

  .error {
    color: var(--color-error);
  }

  @media (max-width: 639px) {
    section {
      grid-template-columns: minmax(0, 1fr) auto auto;
      padding: var(--space-2) var(--space-4);
    }

    .position {
      grid-area: 2 / 1 / auto / -1;
    }

    /* Phones have keys for that. */
    .volume {
      display: none;
    }
  }
</style>
