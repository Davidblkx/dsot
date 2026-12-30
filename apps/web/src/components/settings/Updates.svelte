<script lang="ts">
  import { useClient } from '../../lib/context'
  import { Loader } from '../../lib/loader.svelte'
  import { updater } from '../../lib/stores/updater.svelte'
  import UpdateAction from '../UpdateAction.svelte'
  import Check from './Check.svelte'

  const client = useClient()
  // All parts of DSOT have the same version.
  const health = new Loader(() => client.health())
  let update = $derived(updater.update)
  let version = $derived(update?.current_version ?? health.value?.core_version)
  let published = $derived(update?.pub_date ? new Date(update.pub_date) : null)
</script>

<h2>Updates</h2>
<p>This is DSOT {version ? `v${version}` : ''}.</p>
<Check
  label="Check for updates when DSOT starts"
  hint="Asks GitHub for the newest version."
  bind:checked={() => updater.autoCheck, (on) => updater.setAutoCheck(on)}
/>
<div class="row">
  <button
    class="button"
    disabled={updater.checking || updater.installing}
    onclick={() => updater.checkNow(client)}
  >
    {updater.checking ? 'Checking…' : 'Check for updates'}
  </button>
  {#if update && !update.available && !updater.checking && !updater.error}
    <span role="status">Up to date</span>
  {/if}
</div>
{#if updater.error}<p class="notice error" role="alert">{updater.error}</p>{/if}
{#if update?.available}
  <section class="notice stack tight" aria-label="New version">
    <h3>v{update.version} is available</h3>
    {#if published}<p class="muted small">Published on {published.toLocaleDateString()}</p>{/if}
    {#if update.notes}<div class="notes">{update.notes}</div>{/if}
    <div class="row">
      <UpdateAction {update} />
      {#if !update.can_install_in_place}
        <span class="muted small">
          Installed via package manager — download the new package from GitHub.
        </span>
      {:else if updater.installing}
        <span class="muted small" role="status">
          Downloading the new version. DSOT restarts when it is installed.
        </span>
      {/if}
    </div>
  </section>
{/if}

<style>
  .notes {
    max-height: 320px;
    overflow-y: auto;
    white-space: pre-wrap;
  }
</style>
