<script lang="ts">
  import { useClient } from '../lib/context'
  import { plural } from '../lib/format'
  import { Loader } from '../lib/loader.svelte'
  import { notice } from '../lib/stores/notice.svelte'
  import FormModal from './FormModal.svelte'

  interface Props {
    /** What is added, like the name of a track. */
    title: string
    recordings: string[]
    onclose: () => void
  }
  let { title, recordings, onclose }: Props = $props()
  const client = useClient()
  const playlists = new Loader(() => client.listPlaylists())
  const NEW = 'new'
  let chosen = $state(NEW)
  let name = $state('')

  async function add() {
    const changed =
      chosen === NEW
        ? await client.createPlaylist({ name, recording_ids: recordings })
        : await client.addToPlaylist(chosen, recordings)
    notice.show(`Added to the playlist “${changed.name}”.`)
  }
</script>

<FormModal title="Add to playlist" submit="Add" {onclose} action={add}>
  <p class="muted">
    {title}{recordings.length > 1 ? `, ${plural(recordings.length, 'track')}` : ''}
  </p>
  {#if playlists.error}<p class="notice error" role="alert">{playlists.error}</p>{/if}
  <label class="field">
    <span>Playlist</span>
    <select bind:value={chosen}>
      <option value={NEW}>New playlist…</option>
      {#each playlists.value ?? [] as playlist (playlist.id)}
        <option value={playlist.id}>{playlist.name}</option>
      {/each}
    </select>
  </label>
  {#if chosen === NEW}
    <label class="field"><span>Name</span><input bind:value={name} required /></label>
  {/if}
</FormModal>
