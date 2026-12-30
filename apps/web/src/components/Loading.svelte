<script lang="ts" generics="Value">
  import type { Snippet } from 'svelte'

  import type { Loader } from '../lib/loader.svelte'

  /** Shows what was loaded, or why it was not. */
  let { of, children }: { of: Loader<Value>; children: Snippet<[Value]> } = $props()
</script>

{#if of.error}
  <div class="notice error row between" role="alert">
    <span>{of.error}</span>
    <button class="button small" onclick={of.reload}>Try again</button>
  </div>
{/if}
{#if of.value !== undefined}
  {@render children(of.value)}
{:else if !of.error}
  <p class="muted" role="status">Loading…</p>
{/if}
