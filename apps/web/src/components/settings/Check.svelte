<script lang="ts">
  interface Props {
    label: string
    checked: boolean
    hint?: string
    disabled?: boolean
  }
  let { label, checked = $bindable(), hint, disabled = false }: Props = $props()
</script>

<label class="check">
  <input type="checkbox" bind:checked {disabled} />
  <span>
    {label}
    {#if hint}<br /><span class="muted small">{hint}</span>{/if}
  </span>
</label>
