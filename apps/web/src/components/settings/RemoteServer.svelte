<script lang="ts">
  import { useClient } from '../../lib/context'
  import { Action } from '../../lib/loader.svelte'

  const KEY = 'dsot.remote'
  const client = useClient()
  const opening = new Action()
  let url = $state(localStorage.getItem(KEY) ?? '')

  async function open(event: SubmitEvent) {
    event.preventDefault()
    await opening.run(async () => {
      await client.openRemoteServer?.(url)
      localStorage.setItem(KEY, url)
    })
  }
</script>

<form class="card" onsubmit={open}>
  <h2>Another DSOT server</h2>
  <p class="muted">Opens the interface of a server in a new window, with its library and login.</p>
  <div class="row">
    <input
      class="grow"
      type="url"
      bind:value={url}
      aria-label="Address of the server"
      placeholder="http://nas:8080"
      required
    />
    <button class="button" disabled={opening.busy}>Open</button>
  </div>
  {#if opening.error}<p class="notice error" role="alert">{opening.error}</p>{/if}
</form>
