<script lang="ts">
  import { Action } from '../lib/loader.svelte'
  import { notice } from '../lib/stores/notice.svelte'
  import { player } from '../lib/stores/player.svelte'
  import AddToPlaylistModal from './AddToPlaylistModal.svelte'
  import Icon from './Icon.svelte'
  import Modal from './Modal.svelte'

  /** A button for what else can be done with recordings than playing them. */
  let { title, recordings }: { title: string; recordings: string[] } = $props()
  let open = $state<'menu' | 'playlist' | null>(null)
  const action = new Action()

  async function enqueue(next: boolean) {
    if (!(await action.run(() => player.enqueue(recordings, next)))) return
    open = null
    notice.show(next ? `“${title}” plays next.` : `“${title}” was added to the queue.`)
  }
</script>

<button
  class="button plain"
  type="button"
  aria-label="More for {title}"
  title="Queue and playlists"
  onclick={() => (open = 'menu')}
>
  <Icon name="more" />
</button>
{#if open === 'menu'}
  <Modal {title} onclose={() => (open = null)}>
    <div class="stack tight">
      <button class="button" type="button" disabled={action.busy} onclick={() => enqueue(true)}>
        Play next
      </button>
      <button class="button" type="button" disabled={action.busy} onclick={() => enqueue(false)}>
        Add to queue
      </button>
      <button class="button" type="button" onclick={() => (open = 'playlist')}>
        Add to playlist…
      </button>
    </div>
    {#if action.error}<p class="notice error" role="alert">{action.error}</p>{/if}
  </Modal>
{:else if open === 'playlist'}
  <AddToPlaylistModal {title} {recordings} onclose={() => (open = null)} />
{/if}

<style>
  .plain {
    min-height: 32px;
    padding: var(--space-1);
  }
</style>
