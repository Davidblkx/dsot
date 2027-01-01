<script lang="ts">
  import { SYNCED_SECTIONS, type SyncedTab } from '../../lib/config/synced'

  /** `overridden` are the settings with an environment variable. */
  let { tab, overridden }: { tab: SyncedTab; overridden: string[] } = $props()
  let here = $derived(
    overridden.filter((key) => SYNCED_SECTIONS[tab].some((name) => key.startsWith(`${name}.`))),
  )
</script>

<div class="stack tight">
  <p class="row">
    <span class="badge info">Synced across devices</span>
    <span class="muted">Changes apply to all your paired devices.</span>
  </p>
  {#if here.length > 0}
    <p class="muted small">
      This device ignores the synced value of
      {#each here as key, index (key)}{index > 0 ? ', ' : ''}<span class="mono">{key}</span>{/each},
      because an environment variable sets it. Changing that here only affects your other devices.
    </p>
  {/if}
</div>
