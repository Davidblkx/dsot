<script lang="ts">
  import { HIDDEN } from '../../lib/config/patch'

  interface Props {
    label: string
    /** `***` if it is set, but not known here. */
    value: string | null
    hint?: string
  }
  let { label, value = $bindable(), hint }: Props = $props()
  // svelte-ignore state_referenced_locally
  const before = value
  let isHidden = $derived(value !== null && HIDDEN.includes(value))
</script>

<div class="field">
  <label class="field">
    <span>{label}</span>
    <input
      type="password"
      autocomplete="off"
      placeholder={isHidden ? '••••••••' : 'Not set'}
      bind:value={() => (isHidden ? '' : (value ?? '')), (text) => (value = text || before)}
    />
  </label>
  {#if hint}<p class="muted small">{hint}</p>{/if}
  {#if isHidden}
    <div class="row">
      <button
        class="button small"
        type="button"
        aria-label="Remove {label}"
        onclick={() => (value = null)}
      >
        Remove
      </button>
    </div>
  {/if}
</div>
