<script lang="ts">
  import AuthCard from '../components/AuthCard.svelte'
  import { Action } from '../lib/loader.svelte'
  import type { AuthStore } from '../lib/stores/auth.svelte'

  let { auth }: { auth: AuthStore } = $props()
  let password = $state('')
  const task = new Action()

  async function onsubmit(event: SubmitEvent) {
    event.preventDefault()
    if (!(await task.run(() => auth.login(password)))) password = ''
  }
</script>

<AuthCard>
  <h1>Log in</h1>
  {#if auth.health}<p class="muted">DSOT on {auth.health.device_name}</p>{/if}
  <form class="stack tight" {onsubmit}>
    <label class="field">
      <span>Password</span>
      <input type="password" bind:value={password} autocomplete="current-password" required />
    </label>
    {#if task.error}<p class="notice error" role="alert">{task.error}</p>{/if}
    <button class="button primary" disabled={task.busy}>Log in</button>
  </form>
</AuthCard>
