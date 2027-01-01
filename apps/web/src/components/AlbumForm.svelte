<script lang="ts">
  import { ALBUM_TYPES } from '../lib/albums'
  import type { Artist, Composer, ReleaseGroup, ReleaseGroupPatch } from '../lib/client'
  import { useClient } from '../lib/context'
  import { Loader } from '../lib/loader.svelte'
  import FormModal from './FormModal.svelte'
  import Loading from './Loading.svelte'
  import Picker, { type Person } from './Picker.svelte'

  interface Props {
    album: ReleaseGroup
    composers: Composer[]
    contributors: Artist[]
    onclose: () => void
    onsaved: () => unknown
  }
  const initial: Props = $props()
  // What is behind the form can change while it is open.
  // svelte-ignore state_referenced_locally
  const { album, onclose, onsaved } = initial
  const client = useClient()
  const people = new Loader(async () => {
    const [artists, composers] = await Promise.all([client.listArtists(), client.listComposers()])
    return { composers, artists: artists.filter(({ id }) => id !== album.artist_id) }
  })
  let title = $state(album.title)
  let type = $state(album.primary_type)
  let year = $state<number | null | undefined>(album.first_release_year)
  // What is saved, to only send the rest again after a failure.
  // svelte-ignore state_referenced_locally
  let saved = { composers: initial.composers, contributors: initial.contributors }
  // svelte-ignore state_referenced_locally
  let composers = $state.raw<Person[]>(initial.composers)
  // svelte-ignore state_referenced_locally
  let contributors = $state.raw<Person[]>(initial.contributors)
  const types = Object.entries({ [album.primary_type]: album.primary_type, ...ALBUM_TYPES })

  const has = (people: Person[], id: string) => people.some((person) => person.id === id)
  const ids = (people: Person[]) => people.map(({ id }) => id)

  async function save() {
    const patch: ReleaseGroupPatch = {}
    if (title !== album.title) patch.title = title
    if (type !== album.primary_type) patch.primary_type = type
    if ((year ?? null) !== album.first_release_year) patch.first_release_year = year ?? null
    if (Object.keys(patch).length > 0) await client.updateReleaseGroup(album.id, patch)
    if (ids(composers).join() !== ids(saved.composers).join()) {
      saved.composers = await client.setAlbumComposers(album.id, ids(composers))
    }
    for (const { id } of contributors.filter(({ id }) => !has(saved.contributors, id))) {
      saved.contributors = await client.addAlbumContributor(album.id, id)
    }
    for (const { id } of saved.contributors.filter(({ id }) => !has(contributors, id))) {
      saved.contributors = await client.removeAlbumContributor(album.id, id)
    }
    await onsaved()
  }
</script>

<FormModal title="Edit album" {onclose} action={save}>
  <label class="field"><span>Title</span><input bind:value={title} required /></label>
  <div class="fields">
    <label class="field">
      <span>Original year</span>
      <input type="number" min="1000" max="9999" bind:value={year} placeholder="1959" />
    </label>
    <label class="field">
      <span>Type</span>
      <select bind:value={type}>
        {#each types as [value, name] (value)}<option {value}>{name}</option>{/each}
      </select>
    </label>
  </div>
  <p class="muted small">
    The original year is when the music first came out. Without one, that of the earliest release
    counts.
  </p>
  <Loading of={people}>
    {#snippet children(all)}
      <Picker label="Composers" noun="composer" bind:chosen={composers} choices={all.composers} />
      <Picker
        label="Contributing artists"
        noun="artist"
        bind:chosen={contributors}
        choices={all.artists}
      />
    {/snippet}
  </Loading>
  <p class="muted small">
    The album is also listed under “Appears on” for each contributing artist. New composers are
    added in the library.
  </p>
</FormModal>
