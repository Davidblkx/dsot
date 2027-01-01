<script lang="ts">
  import type { Config } from '../../lib/client'

  let { config = $bindable() }: { config: Config } = $props()
</script>

<p class="muted">
  Every queue is kept, so that you can go on with it later. Starting a new one deletes those that
  are not worth it, but never one that a device is using.
</p>
<div class="fields">
  <label class="field">
    <span>Delete queues shorter than, in minutes</span>
    <input
      type="number"
      min="0"
      step="any"
      required
      bind:value={
        () => Math.round((config.playback.queue_prune_min_duration_secs / 60) * 100) / 100,
        (minutes) =>
          (config.playback.queue_prune_min_duration_secs = Math.round((minutes ?? 0) * 60))
      }
    />
    <span class="muted small">0 to keep short queues.</span>
  </label>
  <label class="field">
    <span>…if they also have at most so many tracks</span>
    <input type="number" min="0" required bind:value={config.playback.queue_prune_min_tracks} />
    <span class="muted small">0 to keep short queues.</span>
  </label>
  <label class="field">
    <span>Most queues to keep</span>
    <input type="number" min="0" required bind:value={config.playback.queue_max_saved} />
    <span class="muted small">The oldest ones are deleted. 0 for no limit.</span>
  </label>
</div>
