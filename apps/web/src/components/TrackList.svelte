<script lang="ts">
  import type { TrackDetails } from '../lib/client'
  import { duration } from '../lib/format'

  interface Props {
    tracks: TrackDetails[]
    /** Adds a button to remove tracks. */
    onremove?: (track: TrackDetails) => void
  }
  let { tracks, onremove }: Props = $props()
  let hasDiscs = $derived(tracks.some((track) => track.disc_number > 1))
</script>

{#if tracks.length === 0}
  <p class="muted">No tracks yet.</p>
{:else}
  <ol class="list">
    {#each tracks as track (track.id)}
      <li>
        <span class="muted number">
          {hasDiscs ? `${track.disc_number}-` : ''}{track.position}
        </span>
        <a class="grow" href="/recordings/{track.recording_id}">
          {track.title}
          {#if track.artist}<span class="muted small">{track.artist}</span>{/if}
        </a>
        <span class="muted number">{duration(track.duration_ms)}</span>
        {#if onremove}
          <button
            class="button plain danger small"
            aria-label="Remove {track.title}"
            onclick={() => onremove(track)}
          >
            Remove
          </button>
        {/if}
      </li>
    {/each}
  </ol>
{/if}

<style>
  .number {
    min-width: 2.5em;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  a {
    color: var(--color-text-primary);
  }
</style>
