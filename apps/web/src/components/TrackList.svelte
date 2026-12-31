<script lang="ts">
  import type { ReleaseDetails, TrackDetails } from '../lib/client'
  import { duration } from '../lib/format'
  import { player } from '../lib/stores/player.svelte'
  import PlayButton from './PlayButton.svelte'

  interface Props {
    release: ReleaseDetails
    /** Adds a button to remove tracks. */
    onremove?: (track: TrackDetails) => void
  }
  let { release, onremove }: Props = $props()
  let tracks = $derived(release.tracks)
  const play = (track: TrackDetails) =>
    player.playAsset({
      asset_id: track.playable_asset_id ?? '',
      recording_id: track.recording_id,
      title: track.title,
      artist: track.artist ?? release.artist?.name ?? null,
      release_id: release.id,
      release_title: release.title,
      duration_ms: track.duration_ms,
    })
  let hasFiles = $derived(tracks.some((track) => track.playable_asset_id !== null))
  let hasDiscs = $derived(tracks.some((track) => track.disc_number > 1))
</script>

{#if tracks.length === 0}
  <p class="muted">No tracks yet.</p>
{:else}
  <ol class="list">
    {#each tracks as track (track.id)}
      <li class={{ current: player.isCurrent(track.recording_id) }}>
        <span class="muted number">
          {hasDiscs ? `${track.disc_number}-` : ''}{track.position}
        </span>
        {#if track.playable_asset_id}
          <PlayButton
            recording={track.recording_id}
            title={track.title}
            onplay={() => play(track)}
          />
        {:else if hasFiles}
          <span class="gap"></span>
        {/if}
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

  /* As wide as the button of the others. */
  .gap {
    width: 32px;
  }

  a {
    color: var(--color-text-primary);
  }

  .current a {
    color: var(--color-accent);
  }
</style>
