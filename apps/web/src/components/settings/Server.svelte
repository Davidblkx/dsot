<script lang="ts">
  import type { Config } from '../../lib/client'
  import Check from './Check.svelte'
  import Text from './Text.svelte'

  let { config = $bindable() }: { config: Config } = $props()
</script>

<h2>HTTP server of <span class="mono">dsot serve</span></h2>
<Check label="Offer this interface and the API" bind:checked={config.http.enabled} />
<Check
  label="Require a login"
  bind:checked={config.http.auth_required}
  hint="Without it, the server only works on the device itself."
/>
<Check
  label="Only send cookies over HTTPS"
  bind:checked={config.http.secure_cookies}
  hint="Turn this on behind a proxy with HTTPS. Logging in over HTTP then does not work."
/>
<div class="fields">
  <Text
    label="Address"
    bind:value={config.http.bind}
    required
    hint="127.0.0.1:8080 is only this device, 0.0.0.0:8080 the whole network."
  />
  <Text
    label="Folder of the web interface"
    bind:value={config.http.web_dir}
    placeholder="web in the data folder"
  />
  <Text
    label="Download of the web interface"
    bind:value={config.http.web_release_url}
    placeholder="The release of this version"
  />
</div>
