<script lang="ts">
  import Confirm from '../components/Confirm.svelte'
  import ItemList from '../components/ItemList.svelte'
  import Loading from '../components/Loading.svelte'
  import PlaylistForm from '../components/PlaylistForm.svelte'
  import type { PlaylistDetails } from '../lib/client'
  import { useClient } from '../lib/context'
  import { duration, plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import { player } from '../lib/stores/player.svelte'
  import { router } from '../lib/stores/router.svelte'

  let { id }: { id: string } = $props()
  const client = useClient()
  const playlist = new Loader(() => client.getPlaylist(id))
  const change = new Action()
  let editing = $state(false)
  const length = ({ items }: PlaylistDetails) =>
    items.reduce((sum, item) => sum + (item.duration_ms ?? 0), 0)

  const edit = (action: () => Promise<PlaylistDetails>) =>
    change.run(async () => {
      playlist.value = await action()
    })
  const duplicate = () =>
    change.run(async () => {
      const copy = await client.duplicatePlaylist(id)
      router.go(`/playlists/${copy.id}`)
    })
</script>

<Loading of={playlist}>
  {#snippet children(shown)}
    <div class="row between">
      <div>
        <h1>{shown.name}</h1>
        {#if shown.description}<p>{shown.description}</p>{/if}
        <p class="muted">
          {plural(shown.items.length, 'track')} · {duration(length(shown))}
        </p>
      </div>
      <div class="row">
        <button
          class="button primary small"
          disabled={shown.items.length === 0}
          onclick={() => player.start({ playlist_id: id }, shown.name)}
        >
          Play playlist
        </button>
        <button class="button small" onclick={() => (editing = true)}>Edit</button>
        <button class="button small" disabled={change.busy} onclick={duplicate}>Duplicate</button>
        <Confirm
          label="Delete"
          title="Delete {shown.name}?"
          action={async () => {
            await client.deletePlaylist(id)
            router.go('/playlists', { replace: true })
          }}
        >
          The playlist disappears from all of your devices. The music stays, and so do queues that
          were started with it.
        </Confirm>
      </div>
    </div>
    {#if change.error}<p class="notice error" role="alert">{change.error}</p>{/if}
    {#if shown.items.length === 0}
      <p class="muted">
        Nothing is in this playlist yet. Add tracks and albums with the “…” button next to them.
      </p>
    {:else}
      <ItemList
        label="Tracks in the playlist"
        items={shown.items}
        current={null}
        busy={change.busy}
        onplay={(item, index) => player.start({ playlist_id: id, start_index: index }, item.title)}
        onmove={(item, index) => edit(() => client.reorderPlaylistItem(id, item.id, index))}
        onremove={(item) => edit(() => client.removePlaylistItem(id, item.id))}
      />
      <p class="muted small">
        Playing it starts a queue with these tracks. Changes made here later do not change that
        queue, unless you sync it on the <a href="/queues">Queues</a> page.
      </p>
    {/if}
    {#if editing}
      <PlaylistForm playlist={shown} onclose={() => (editing = false)} onsaved={playlist.reload} />
    {/if}
  {/snippet}
</Loading>
