<script lang="ts">
  import Confirm from '../components/Confirm.svelte'
  import FormModal from '../components/FormModal.svelte'
  import ItemList from '../components/ItemList.svelte'
  import Loading from '../components/Loading.svelte'
  import LoopButton from '../components/LoopButton.svelte'
  import type { DsotClient, ListItem, QueueDetails } from '../lib/client'
  import { useClient } from '../lib/context'
  import { duration, moment, plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import { notice } from '../lib/stores/notice.svelte'
  import { player } from '../lib/stores/player.svelte'

  const REFRESH_MS = 5000
  const client = useClient()
  const change = new Action()
  let queue = $derived(player.queue)
  let queueId = $derived(queue?.id)
  // Also when another queue is used.
  const saved = new Loader(() => {
    void queueId
    return client.listQueues()
  })
  let others = $derived((saved.value ?? []).filter(({ id }) => id !== queueId))
  let length = $derived(queue?.items.reduce((sum, item) => sum + (item.duration_ms ?? 0), 0) ?? 0)
  let form = $state<'sync' | 'save' | null>(null)
  let name = $state('')
  let playlist = $state('')
  const playlists = new Loader(async () => (form === 'sync' ? await client.listPlaylists() : []))

  $effect(() => {
    void player.refresh()
    // Other devices may change it while this page is open.
    const timer = setInterval(() => void player.refresh(), REFRESH_MS)
    return () => clearInterval(timer)
  })

  const edit = (action: (client: DsotClient, queue: QueueDetails) => Promise<QueueDetails>) =>
    change.run(() => player.change(action))
  const move = (item: ListItem, index: number) =>
    edit((client, { id }) => client.reorderQueueItem(id, item.id, index))
  const remove = (item: ListItem) => edit((client, { id }) => client.removeQueueItem(id, item.id))

  function openForm(shown: QueueDetails, which: 'sync' | 'save') {
    name = shown.name ?? ''
    playlist = shown.source_playlist_id ?? ''
    form = which
  }

  async function save(id: string) {
    const created = await client.saveQueueAsPlaylist(id, name)
    notice.show(`Saved as the playlist “${created.name}”.`)
  }

  async function deleteQueue(id: string) {
    await client.deleteQueue(id)
    await Promise.all([saved.reload(), player.refresh()])
  }
</script>

<h1>Queues</h1>
{#if queue === null}
  <p class="muted">Nothing is in the queue. Play an album, a playlist or a track to start one.</p>
{:else}
  <section class="stack tight" aria-label="Active queue">
    <div class="row between">
      <div>
        <h2>{queue.name ?? 'Queue'}</h2>
        <p class="muted small">
          Started on {queue.device_name} · {plural(queue.items.length, 'track')} · {duration(
            length,
          )}
        </p>
      </div>
      <div class="row">
        {#if player.snapshot.queue_item_id == null}
          <button
            class="button primary small"
            onclick={() => player.resumeQueue(queue.id)}
            disabled={queue.items.length === 0}
          >
            Play
          </button>
        {/if}
        <button
          class="button small"
          disabled={change.busy}
          title="Put everything after the current track in a random order"
          onclick={() => edit((client, { id }) => client.shuffleQueue(id))}
        >
          Shuffle
        </button>
        <LoopButton mode={queue.loop_mode} />
        <button class="button small" onclick={() => openForm(queue, 'sync')}>
          Sync to playlist
        </button>
        <button class="button small" onclick={() => openForm(queue, 'save')}>
          Save as playlist
        </button>
      </div>
    </div>
    {#if change.error}<p class="notice error" role="alert">{change.error}</p>{/if}
    <ItemList
      label="Tracks in the queue"
      items={queue.items}
      current={player.currentItem}
      busy={change.busy}
      onplay={(item) => player.playItem(item)}
      onmove={move}
      onremove={remove}
    />
  </section>
  {#if form === 'save'}
    <FormModal title="Save as playlist" onclose={() => (form = null)} action={() => save(queue.id)}>
      <label class="field"><span>Name</span><input bind:value={name} required /></label>
    </FormModal>
  {:else if form === 'sync'}
    <FormModal
      title="Sync to playlist"
      submit="Sync"
      onclose={() => (form = null)}
      action={() => player.change((client, { id }) => client.syncQueueToPlaylist(id, playlist))}
    >
      <p class="muted">
        The queue gets the tracks of the playlist instead of its own. What plays now goes on.
      </p>
      {#if playlists.error}<p class="notice error" role="alert">{playlists.error}</p>{/if}
      <label class="field">
        <span>Playlist</span>
        <select bind:value={playlist} required>
          <option value="">Choose…</option>
          {#each playlists.value ?? [] as choice (choice.id)}
            <option value={choice.id}>{choice.name}</option>
          {/each}
        </select>
      </label>
    </FormModal>
  {/if}
{/if}

<h2>Saved queues</h2>
<Loading of={saved}>
  {#snippet children()}
    <ul class="list" aria-label="Saved queues">
      {#each others as other (other.id)}
        <li>
          <div class="grow">
            <strong>{other.name ?? 'Queue'}</strong>
            {#if other.live}<span class="badge success">In use</span>{/if}
            <p class="muted small">
              {other.device_name} · {moment(other.updated_at_ms)} · {plural(
                other.track_count,
                'track',
              )} · {duration(other.total_duration_ms)}
              {#if other.active_track_title}· at “{other.active_track_title}”{/if}
            </p>
          </div>
          <button
            class="button small"
            aria-label="Resume {other.name ?? 'the queue'}"
            onclick={() => player.resumeQueue(other.id)}
          >
            Resume
          </button>
          <Confirm
            label="Delete"
            title="Delete {other.name ?? 'the queue'}?"
            action={() => deleteQueue(other.id)}
          >
            The queue disappears from all of your devices. A device that plays it stops at the end
            of the track.
          </Confirm>
        </li>
      {:else}
        <li class="muted">There are no other queues.</li>
      {/each}
    </ul>
  {/snippet}
</Loading>
