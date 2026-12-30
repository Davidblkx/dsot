<script lang="ts">
  import AuthCard from '../components/AuthCard.svelte'
  import { ApiClientError } from '../lib/client'
  import { Action } from '../lib/loader.svelte'
  import type { AuthStore } from '../lib/stores/auth.svelte'

  const MIN_LENGTH = 8
  let { auth }: { auth: AuthStore } = $props()
  let password = $state('')
  let repeated = $state('')
  let problem = $state<string | null>(null)
  let isTaken = $state(false)
  const task = new Action()

  async function onsubmit(event: SubmitEvent) {
    event.preventDefault()
    problem = null
    if (password.length < MIN_LENGTH) problem = `Use at least ${MIN_LENGTH} characters.`
    else if (password !== repeated) problem = 'The passwords are different.'
    else {
      await task.run(async () => {
        try {
          await auth.setup(password)
        } catch (error) {
          isTaken = error instanceof ApiClientError && error.status === 409
          throw error
        }
      })
    }
  }
</script>

<AuthCard>
  <h1>Welcome to DSOT</h1>
  <p class="muted">Create a password for this server. You need it to log in from any browser.</p>
  <form class="stack tight" {onsubmit}>
    <label class="field">
      <span>Password</span>
      <input type="password" bind:value={password} autocomplete="new-password" required />
    </label>
    <label class="field">
      <span>Repeat password</span>
      <input type="password" bind:value={repeated} autocomplete="new-password" required />
    </label>
    {#if problem ?? task.error}
      <p class="notice error" role="alert">{problem ?? task.error}</p>
    {/if}
    <button class="button primary" disabled={task.busy}>Create password</button>
    {#if isTaken}
      <button class="button" type="button" onclick={() => auth.refresh()}>Go to the login</button>
    {/if}
  </form>
</AuthCard>
