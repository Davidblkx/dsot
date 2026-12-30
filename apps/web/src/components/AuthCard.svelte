<script lang="ts">
  import type { Snippet } from 'svelte'

  let { children }: { children: Snippet } = $props()
</script>

<main>
  <img src="/icon.svg" alt="" width="56" height="56" />
  {@render children()}
</main>

<style>
  main {
    max-width: 400px;
    margin: 0 auto;
    min-height: 100dvh;
    display: grid;
    align-content: center;
    gap: var(--space-4);
    padding: var(--space-4);
  }
</style>
