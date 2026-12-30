<script lang="ts">
  interface Props {
    label: string
    /** `null` if it is not set. */
    value: string | null
    placeholder?: string
    hint?: string
    required?: boolean
  }
  let { label, value = $bindable(), placeholder, hint, required = false }: Props = $props()
  const id = $props.id()
</script>

<div class="field">
  <label class="field">
    <span>{label}</span>
    <input
      bind:value={() => value ?? '', (text) => (value = text)}
      {placeholder}
      {required}
      aria-describedby={hint ? id : undefined}
    />
  </label>
  {#if hint}<p {id} class="muted small">{hint}</p>{/if}
</div>
