<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } =
    $props()
  const id = $props.id()

  function open(dialog: HTMLDialogElement) {
    dialog.showModal()
    return () => dialog.close()
  }
</script>

<dialog
  {@attach open}
  aria-labelledby={id}
  oncancel={(event) => {
    event.preventDefault()
    onclose()
  }}
  onclose={({ currentTarget }) => {
    // Browsers close it for a second Escape, even if it has to stay open.
    if (currentTarget.isConnected) currentTarget.showModal()
  }}
>
  <div class="row between">
    <h2 {id}>{title}</h2>
    <button class="button plain small" type="button" onclick={onclose}>Close</button>
  </div>
  {@render children()}
</dialog>

<style>
  dialog {
    /* WebKitGTK would otherwise fill the height of the window. */
    height: fit-content;
    margin: auto;
    align-content: start;
    width: min(640px, calc(100vw - 2 * var(--space-4)));
    max-height: calc(100dvh - 2 * var(--space-4));
    padding: var(--space-6);
    background: var(--color-surface);
    color: var(--color-text-primary);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-lg);
    box-shadow: var(--elevation-overlay);
    overflow: auto;
  }

  dialog[open] {
    display: grid;
    gap: var(--space-4);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 55%);
  }

  h2 {
    font-size: var(--font-size-lg);
  }
</style>
