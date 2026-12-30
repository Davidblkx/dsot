<script lang="ts">
  import type { UpdateInfo } from '../lib/client'
  import { useClient } from '../lib/context'
  import { updater } from '../lib/stores/updater.svelte'

  let { update }: { update: UpdateInfo } = $props()
  const client = useClient()
</script>

{#if update.can_install_in_place}
  <button
    class="button primary"
    disabled={updater.installing}
    aria-busy={updater.installing}
    onclick={() => updater.install(client)}
  >
    {updater.installing ? 'Installing…' : 'Update & Restart'}
  </button>
{:else}
  <a class="button primary" href={update.release_url} target="_blank" rel="noopener noreferrer">
    Download from GitHub
  </a>
{/if}
