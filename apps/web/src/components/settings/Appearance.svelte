<script lang="ts">
  import { theme, type Theme } from '../../lib/stores/theme.svelte'

  const CHOICES: { value: Theme; label: string }[] = [
    { value: 'dark', label: 'Dark' },
    { value: 'light', label: 'Light' },
    { value: 'system', label: 'Like the system' },
  ]
</script>

<fieldset class="stack tight">
  <legend><h2>Theme</h2></legend>
  {#each CHOICES as { value, label } (value)}
    <label class="row">
      <input
        type="radio"
        name="theme"
        {value}
        checked={theme.choice === value}
        onchange={() => theme.set(value)}
      />
      {label}
    </label>
  {/each}
</fieldset>

<style>
  input:not([type='checkbox']) {
    width: 18px;
    min-height: 18px;
    accent-color: var(--color-accent);
  }
</style>
