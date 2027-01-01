<script lang="ts">
  import AlbumList from '../components/AlbumList.svelte'
  import ComposerForm from '../components/ComposerForm.svelte'
  import Confirm from '../components/Confirm.svelte'
  import Loading from '../components/Loading.svelte'
  import { useClient } from '../lib/context'
  import { Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  let { id }: { id: string } = $props()
  const client = useClient()
  const composer = new Loader(() => client.getComposer(id))
  let editing = $state(false)
</script>

<Loading of={composer}>
  {#snippet children(shown)}
    <div class="row between">
      <div>
        <h1>{shown.name}</h1>
        <p class="muted">{['Composer', shown.disambiguation].filter(Boolean).join(' · ')}</p>
      </div>
      <div class="row">
        <button class="button small" onclick={() => (editing = true)}>Edit</button>
        <Confirm
          label="Delete"
          title="Delete {shown.name}?"
          action={async () => {
            await client.deleteComposer(id)
            router.go('/', { replace: true })
          }}
        >
          The composer disappears from all of your devices. The albums stay.
        </Confirm>
      </div>
    </div>
    <AlbumList title="Albums" albums={shown.albums} artists />
    {#if shown.albums.length === 0}
      <p class="muted">
        No albums yet. Open one and choose this composer with its “Edit album” button.
      </p>
    {/if}
    {#if editing}
      <ComposerForm composer={shown} onclose={() => (editing = false)} onsaved={composer.reload} />
    {/if}
  {/snippet}
</Loading>
