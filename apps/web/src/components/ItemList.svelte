<script lang="ts">
  import type { ListItem } from '../lib/client'
  import { duration } from '../lib/format'
  import Icon from './Icon.svelte'

  /** What is in a playlist or queue, in order. */
  interface Props {
    label: string
    items: ListItem[]
    /** The item that plays. */
    current: string | null
    onplay: (item: ListItem, index: number) => void
    onmove: (item: ListItem, index: number) => void
    onremove: (item: ListItem) => void
    /** A change is not done yet. */
    busy: boolean
  }
  let { label, items, current, onplay, onmove, onremove, busy }: Props = $props()
</script>

<ol class="list" aria-label={label}>
  {#each items as item, index (item.id)}
    <li class={{ current: item.id === current }} aria-current={item.id === current || undefined}>
      <span class="muted number">{index + 1}</span>
      <button
        class="title"
        type="button"
        onclick={() => onplay(item, index)}
        disabled={item.playable_asset_id === null}
        aria-label="Play {item.title}"
        title={item.playable_asset_id === null ? 'There is no file of it' : 'Play'}
      >
        <span>{item.title}</span>
        <span class="muted small">
          {[item.artist, item.release_title].filter(Boolean).join(' · ')}
        </span>
      </button>
      <span class="muted number length">{duration(item.duration_ms)}</span>
      <span class="row">
        <button
          class="button plain"
          type="button"
          disabled={busy || index === 0}
          onclick={() => onmove(item, index - 1)}
          aria-label="Move {item.title} up"
          title="Move up"
        >
          <Icon name="up" />
        </button>
        <button
          class="button plain"
          type="button"
          disabled={busy || index === items.length - 1}
          onclick={() => onmove(item, index + 1)}
          aria-label="Move {item.title} down"
          title="Move down"
        >
          <Icon name="down" />
        </button>
        <button
          class="button plain danger"
          type="button"
          disabled={busy}
          onclick={() => onremove(item)}
          aria-label="Remove {item.title}"
          title="Remove"
        >
          ×
        </button>
      </span>
    </li>
  {/each}
</ol>

<style>
  .number {
    min-width: 2em;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .title {
    flex: 1;
    min-width: 0;
    display: grid;
    padding: var(--space-1) 0;
    background: none;
    border: 0;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .title:disabled {
    opacity: 0.55;
    cursor: default;
  }

  .title > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .current .title > :first-child {
    color: var(--color-accent);
    font-weight: 650;
  }

  .row {
    flex-wrap: nowrap;
    gap: 0;
  }

  .button {
    min-width: 32px;
    min-height: 32px;
    padding: var(--space-1);
  }

  @media (max-width: 639px) {
    .length {
      display: none;
    }
  }
</style>
