<script lang="ts">
  import AlbumCredits from '../components/AlbumCredits.svelte'
  import AlbumForm from '../components/AlbumForm.svelte'
  import Confirm from '../components/Confirm.svelte'
  import EditionList from '../components/EditionList.svelte'
  import Loading from '../components/Loading.svelte'
  import { useClient } from '../lib/context'
  import { Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  /** All editions of an album. With `?open=1`, the one to open if that is clear. */
  let { id }: { id: string } = $props()
  const client = useClient()
  const album = new Loader(async () => {
    const found = await client.getReleaseGroup(id)
    if (router.query('open') && found.effective_release_id !== null) {
      router.go(`/releases/${found.effective_release_id}`, { replace: true })
    }
    return found
  })
  let editing = $state(false)
</script>

<Loading of={album}>
  {#snippet children(shown)}
    <div class="row between">
      <div>
        <h1>{shown.title}</h1>
        {#if shown.artist}<a href="/artists/{shown.artist.id}">{shown.artist.name}</a>{/if}
      </div>
      <div class="row">
        <button class="button small" onclick={() => (editing = true)}>Edit album</button>
        {#if shown.releases.length === 0}
          <Confirm
            label="Delete"
            title="Delete {shown.title}?"
            action={async () => {
              await client.deleteReleaseGroup(id)
              router.go(shown.artist ? `/artists/${shown.artist.id}` : '/', { replace: true })
            }}
          >
            This album has no releases.
          </Confirm>
        {/if}
      </div>
    </div>
    <AlbumCredits album={shown} composers={shown.composers} contributors={shown.contributors} />
    {#if shown.releases.length === 0}
      <p class="muted">This album has no releases yet. Add one on the page of its artist.</p>
    {:else}
      {#if shown.effective_release_id === null}
        <p class="muted">Choose an edition. The default one opens right away from then on.</p>
      {/if}
      <EditionList album={shown} editions={shown.releases} current="" onchange={album.reload} />
    {/if}
    {#if editing}
      <AlbumForm
        album={shown}
        composers={shown.composers}
        contributors={shown.contributors}
        onclose={() => (editing = false)}
        onsaved={album.reload}
      />
    {/if}
  {/snippet}
</Loading>
