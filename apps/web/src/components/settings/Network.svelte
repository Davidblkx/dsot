<script lang="ts">
  import type { Config } from '../../lib/client'
  import Check from './Check.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const lines = {
    get text() {
      return config.network.relay_urls.join('\n')
    },
    set text(value: string) {
      config.network.relay_urls = value.split('\n')
    },
  }

  /** Only when done, as this would remove the line that is typed. */
  function tidy() {
    const urls = config.network.relay_urls.map((url) => url.trim())
    config.network.relay_urls = urls.filter(Boolean)
  }
</script>

<Check
  label="Connect to paired devices"
  bind:checked={config.network.enabled}
  hint="Needed to pair, sync, and get files of other devices."
/>
<Check
  label="Sync when DSOT starts"
  bind:checked={config.network.auto_sync_on_start}
  disabled={!config.network.enabled}
/>
<div class="fields">
  <label class="field">
    <span>Sync every so many minutes</span>
    <input
      type="number"
      min="0"
      step="any"
      required
      disabled={!config.network.enabled}
      bind:value={
        () => Math.round((config.network.auto_sync_interval_secs / 60) * 100) / 100,
        (minutes) => (config.network.auto_sync_interval_secs = Math.round((minutes ?? 0) * 60))
      }
    />
    <span class="muted small">0 to never sync regularly.</span>
  </label>
  <label class="field">
    <span>Sync after changes, in seconds</span>
    <input
      type="number"
      min="0"
      required
      disabled={!config.network.enabled}
      bind:value={config.network.auto_sync_debounce_secs}
    />
    <span class="muted small">
      Waits until nothing changed for so long. 0 to not sync after changes.
    </span>
  </label>
</div>
<Check
  label="Use relays"
  bind:checked={config.network.relay_enabled}
  hint="Without them, devices only find each other in the same network."
/>
<label class="field">
  <span>Own relays, one URL per line</span>
  <textarea
    class="mono"
    rows="3"
    bind:value={lines.text}
    onchange={tidy}
    disabled={!config.network.relay_enabled}
    placeholder="The public relays of Iroh"></textarea>
</label>
<label class="field">
  <span>Priority of paired devices as a source of files</span>
  <input
    type="number"
    min="0"
    max="65535"
    bind:value={config.network.peer_priority}
    required
    style:max-width="160px"
  />
  <span class="muted small">Lower is tried first.</span>
</label>
