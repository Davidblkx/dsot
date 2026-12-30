<script lang="ts">
  import { useClient } from '../lib/context'
  import { Action } from '../lib/loader.svelte'

  interface Props {
    label: string
    value: string
    hint?: string
    required?: boolean
  }
  let { label, value = $bindable(), hint, required = false }: Props = $props()
  const client = useClient()
  const picking = new Action()
  const hintId = $props.id()

  const pick = () =>
    picking.run(async () => {
      value = (await client.pickFolder?.()) ?? value
    })
</script>

<div class="field">
  <label class="field">
    <span>{label}</span>
    <input class="mono" bind:value {required} aria-describedby={hint ? hintId : undefined} />
  </label>
  {#if hint}<p id={hintId} class="muted small">{hint}</p>{/if}
  {#if client.capabilities.canPickNativeFolder}
    <div class="row">
      <button class="button small" type="button" disabled={picking.busy} onclick={pick}>
        Choose folder…
      </button>
    </div>
  {/if}
  {#if picking.error}<p class="notice error" role="alert">{picking.error}</p>{/if}
</div>
