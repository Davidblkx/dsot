<script lang="ts">
  import type { Artist } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional } from '../lib/format'
  import FormModal from './FormModal.svelte'

  interface Props {
    /** To change; a new one if missing. */
    artist?: Artist
    onclose: () => void
    onsaved: (artist: Artist) => unknown
  }
  let { artist, onclose, onsaved }: Props = $props()
  const client = useClient()
  // svelte-ignore state_referenced_locally
  let name = $state(artist?.name ?? '')
  // svelte-ignore state_referenced_locally
  let sortName = $state(artist?.sort_name ?? '')
  // svelte-ignore state_referenced_locally
  let disambiguation = $state(artist?.disambiguation ?? '')

  async function save() {
    const saved = artist
      ? await client.updateArtist(artist.id, { name, sort_name: sortName, disambiguation })
      : await client.createArtist({
          name,
          sort_name: optional(sortName),
          disambiguation: optional(disambiguation),
        })
    await onsaved(saved)
  }
</script>

<FormModal title={artist ? 'Edit artist' : 'Add artist'} {onclose} action={save}>
  <label class="field"><span>Name</span><input bind:value={name} required /></label>
  <label class="field">
    <span>Sort name</span>
    <input bind:value={sortName} placeholder="Beatles, The" />
  </label>
  <label class="field">
    <span>Disambiguation</span>
    <input bind:value={disambiguation} placeholder="To tell artists with this name apart" />
  </label>
</FormModal>
