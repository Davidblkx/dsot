<script lang="ts" module>
  export interface Order<Item> {
    name: string
    compare: (a: Item, b: Item) => number
  }

  const VIEWS = [
    ['list', 'List'],
    ['grid', 'Grid'],
  ] as const
</script>

<script lang="ts" generics="Item extends { id: string }">
  import type { Snippet } from 'svelte'

  import { plural } from '../lib/format'
  import Icon from './Icon.svelte'

  interface Props {
    items: Item[]
    /** What one of them is called. */
    noun: string
    /** What the filter looks at. */
    text: (item: Item) => string
    href: (item: Item) => string
    /** The first one is used at the start. */
    orders: Order<Item>[]
    /** The content of a line, or of a card. */
    line: Snippet<[Item]>
    card: Snippet<[Item]>
  }
  let { items, noun, text, href, orders, line, card }: Props = $props()
  let filter = $state('')
  // svelte-ignore state_referenced_locally
  let order = $state(orders[0]?.name)
  let view = $state(localStorage.getItem('dsot.library.view') === 'grid' ? 'grid' : 'list')

  let shown = $derived.by(() => {
    const wanted = filter.trim().toLowerCase()
    return items
      .filter((item) => text(item).toLowerCase().includes(wanted))
      .sort(orders.find(({ name }) => name === order)?.compare)
  })

  function show(kind: 'list' | 'grid') {
    view = kind
    localStorage.setItem('dsot.library.view', kind)
  }
</script>

<div class="row">
  <input class="grow" bind:value={filter} aria-label="Filter {noun}s" placeholder="Filter" />
  <label class="row">
    <span class="muted">Sort by</span>
    <select bind:value={order} style:width="auto">
      {#each orders as { name } (name)}<option value={name}>{name}</option>{/each}
    </select>
  </label>
  <div class="row" role="group" aria-label="View">
    {#each VIEWS as [kind, label] (kind)}
      <button
        class="button small"
        aria-pressed={view === kind}
        onclick={() => show(kind)}
        aria-label={label}
        title={label}
      >
        <Icon name={kind} />
      </button>
    {/each}
  </div>
  <span class="muted">{plural(items.length, noun)}</span>
</div>
<ul class={view}>
  {#each shown as item (item.id)}
    <li>
      <a class={view === 'grid' ? 'card' : 'item'} href={href(item)}>
        {#if view === 'grid'}{@render card(item)}{:else}{@render line(item)}{/if}
      </a>
    </li>
  {:else}
    <li class="muted">No {noun} matches “{filter}”.</li>
  {/each}
</ul>

<style>
  /* Goes into a line of its own on phones. */
  input.grow {
    min-width: 180px;
  }

  [aria-pressed='true'] {
    border-color: var(--color-accent);
    color: var(--color-accent);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 200px), 1fr));
    gap: var(--space-4);
  }

  .grid .card {
    height: 100%;
    gap: var(--space-1);
    color: var(--color-text-primary);
    overflow-wrap: anywhere;
  }

  .grid .card:hover {
    border-color: var(--color-accent);
  }
</style>
