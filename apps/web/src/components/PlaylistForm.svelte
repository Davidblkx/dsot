<script lang="ts">
  import type { Playlist } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional } from '../lib/format'
  import FormModal from './FormModal.svelte'

  interface Props {
    /** Without one, a new one is created. */
    playlist?: Playlist
    onclose: () => void
    onsaved: (playlist: Playlist) => unknown
  }
  let { playlist, onclose, onsaved }: Props = $props()
  const client = useClient()
  // svelte-ignore state_referenced_locally
  let form = $state({ name: playlist?.name ?? '', description: playlist?.description ?? '' })

  async function save() {
    const { name, description } = form
    const saved = playlist
      ? await client.updatePlaylist(playlist.id, { name, description })
      : await client.createPlaylist({ name, description: optional(description) })
    await onsaved(saved)
  }
</script>

<FormModal title={playlist ? 'Edit playlist' : 'New playlist'} {onclose} action={save}>
  <label class="field"><span>Name</span><input bind:value={form.name} required /></label>
  <label class="field">
    <span>Description</span><textarea rows="2" bind:value={form.description}></textarea>
  </label>
</FormModal>
