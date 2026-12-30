<script lang="ts">
  import { updater } from '../lib/stores/updater.svelte'
  import UpdateAction from './UpdateAction.svelte'
</script>

{#if updater.update && updater.announced}
  <section class="notice" aria-label="Update">
    <div class="row">
      <p role="status">DSOT v{updater.update.version} is available</p>
      <a href="/settings?tab=Updates">What is new</a>
      <UpdateAction update={updater.update} />
      <button
        class="button plain"
        disabled={updater.installing}
        onclick={() => updater.dismiss()}
        aria-label="Dismiss"
        title="Dismiss"
      >
        ×
      </button>
    </div>
    {#if updater.error}<p role="alert">{updater.error}</p>{/if}
  </section>
{/if}

<style>
  section {
    margin: var(--space-4) var(--space-6) 0;
  }

  [role='status'] {
    flex: 1;
  }

  [role='alert'] {
    margin-top: var(--space-2);
    color: var(--color-error);
  }

  @media (max-width: 639px) {
    section {
      margin: var(--space-3) var(--space-4) 0;
    }
  }
</style>
