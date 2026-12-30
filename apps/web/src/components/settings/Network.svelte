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
