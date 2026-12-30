<script lang="ts">
  import type { Snippet } from 'svelte'

  import { Action } from '../lib/loader.svelte'
  import Modal from './Modal.svelte'

  interface Props {
    /** Of the button that asks. */
    label: string
    title: string
    /** Of the button that does it. */
    confirm?: string
    action: () => Promise<unknown>
    children: Snippet
  }
  let { label, title, confirm = label, action, children }: Props = $props()
  let open = $state(false)
  const task = new Action()

  async function accept() {
    if (await task.run(action)) open = false
  }
</script>

<button class="button danger small" type="button" onclick={() => (open = true)}>{label}</button>
{#if open}
  <Modal {title} onclose={() => (open = false)}>
    <p>{@render children()}</p>
    {#if task.error}<p class="notice error" role="alert">{task.error}</p>{/if}
    <div class="row">
      <button class="button danger" type="button" disabled={task.busy} onclick={accept}>
        {confirm}
      </button>
      <button class="button" type="button" onclick={() => (open = false)}>Cancel</button>
    </div>
  </Modal>
{/if}
