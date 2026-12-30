<script lang="ts">
  import { router } from '../lib/stores/router.svelte'
  import Icon from './Icon.svelte'

  const DELAY_MS = 200
  let input: HTMLInputElement
  let text = $state(router.query('q'))
  let timer: ReturnType<typeof setTimeout> | undefined

  function show() {
    clearTimeout(timer)
    const isOpen = router.path === '/search'
    if (text.trim() === '' && !isOpen) return
    const query = new URLSearchParams({ q: text.trim() })
    router.go(`/search?${query}`, { replace: isOpen })
  }

  function onkeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement
    const isTyping = target.closest('input, textarea, select, dialog, [contenteditable]')
    if (event.key !== '/' || isTyping || event.ctrlKey || event.metaKey || event.altKey) return
    event.preventDefault()
    input.focus()
    input.select()
  }

  $effect(() => {
    if (router.path !== '/search') text = ''
    return () => clearTimeout(timer)
  })
</script>

<svelte:window {onkeydown} />

<form
  role="search"
  onsubmit={(event) => {
    event.preventDefault()
    show()
  }}
>
  <Icon name="search" />
  <input
    bind:this={input}
    bind:value={text}
    oninput={() => {
      clearTimeout(timer)
      timer = setTimeout(show, DELAY_MS)
    }}
    type="search"
    aria-label="Search the library"
    placeholder="Search the library"
    autocomplete="off"
  />
  <kbd class="muted" aria-hidden="true">/</kbd>
</form>

<style>
  form {
    position: relative;
    flex: 1;
    max-width: 560px;
    display: flex;
    align-items: center;
    color: var(--color-text-secondary);
  }

  form > :global(svg) {
    position: absolute;
    left: var(--space-3);
  }

  input:not([type='checkbox']) {
    padding-left: 42px;
    padding-right: 36px;
    color: var(--color-text-primary);
    background: var(--color-surface);
  }

  kbd {
    position: absolute;
    right: var(--space-3);
    font: var(--font-size-xs) var(--font-mono);
    pointer-events: none;
  }

  input:focus + kbd {
    display: none;
  }
</style>
