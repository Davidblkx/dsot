<script lang="ts">
  import Confirm from '../components/Confirm.svelte'
  import Loading from '../components/Loading.svelte'
  import PlaylistForm from '../components/PlaylistForm.svelte'
  import { useClient } from '../lib/context'
  import { duration, plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import { player } from '../lib/stores/player.svelte'
  import { router } from '../lib/stores/router.svelte'

  const client = useClient()
  const playlists = new Loader(() => client.listPlaylists())
  const copying = new Action()
  let adding = $state(false)

  const duplicate = (id: string) =>
    copying.run(async () => {
      await client.duplicatePlaylist(id)
      await playlists.reload()
    })
</script>

<div class="row between">
  <h1>Playlists</h1>
  <button class="button primary" onclick={() => (adding = true)}>New playlist</button>
</div>
{#if copying.error}<p class="notice error" role="alert">{copying.error}</p>{/if}
<Loading of={playlists}>
  {#snippet children(all)}
    <ul class="list" aria-label="Playlists">
      {#each all as playlist (playlist.id)}
        <li>
          <a class="grow" href="/playlists/{playlist.id}">
            {playlist.name}
            <span class="muted small">
              {plural(playlist.track_count, 'track')} · {duration(playlist.total_duration_ms)}
            </span>
          </a>
          <button
            class="button small"
            disabled={playlist.track_count === 0}
            aria-label="Play {playlist.name}"
            onclick={() => player.start({ playlist_id: playlist.id }, playlist.name)}
          >
            Play
          </button>
          <button
            class="button small"
            disabled={copying.busy}
            aria-label="Duplicate {playlist.name}"
            onclick={() => duplicate(playlist.id)}
          >
            Duplicate
          </button>
          <Confirm
            label="Delete"
            title="Delete {playlist.name}?"
            action={async () => {
              await client.deletePlaylist(playlist.id)
              await playlists.reload()
            }}
          >
            The playlist disappears from all of your devices. The music stays, and so do queues that
            were started with it.
          </Confirm>
        </li>
      {:else}
        <li class="muted">There are no playlists yet.</li>
      {/each}
    </ul>
  {/snippet}
</Loading>
{#if adding}
  <PlaylistForm
    onclose={() => (adding = false)}
    onsaved={(playlist) => router.go(`/playlists/${playlist.id}`)}
  />
{/if}
