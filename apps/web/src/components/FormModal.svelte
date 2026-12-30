<script lang="ts">
  import type { Snippet } from 'svelte'

  import { Action } from '../lib/loader.svelte'
  import Modal from './Modal.svelte'

  interface Props {
    title: string
    submit?: string
    onclose: () => void
    /** Closes the form if it works. */
    action: () => Promise<unknown>
    children: Snippet
  }
  let { title, submit = 'Save', onclose, action, children }: Props = $props()
  const task = new Action()

  async function onsubmit(event: SubmitEvent) {
    event.preventDefault()
    if (await task.run(action)) onclose()
  }
</script>

<Modal {title} {onclose}>
  <form class="stack tight" {onsubmit}>
    {@render children()}
    {#if task.error}<p class="notice error" role="alert">{task.error}</p>{/if}
    <div class="row">
      <button class="button primary" disabled={task.busy}>{submit}</button>
      <button class="button" type="button" onclick={onclose}>Cancel</button>
    </div>
  </form>
</Modal>
