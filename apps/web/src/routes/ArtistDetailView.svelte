<script lang="ts">
  import AlbumList from '../components/AlbumList.svelte'
  import ArtistEnrichModal from '../components/ArtistEnrichModal.svelte'
  import ArtistForm from '../components/ArtistForm.svelte'
  import Confirm from '../components/Confirm.svelte'
  import FormModal from '../components/FormModal.svelte'
  import Loading from '../components/Loading.svelte'
  import ReleaseForm from '../components/ReleaseForm.svelte'
  import type { ArtistDiscography } from '../lib/client'
  import { useClient } from '../lib/context'
  import { Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  let { id }: { id: string } = $props()
  const client = useClient()
  const page = new Loader(() => client.getArtist(id))
  const SECTIONS: [keyof ArtistDiscography, string][] = [
    ['albums', 'Albums'],
    ['live_albums', 'Live Albums'],
    ['eps_and_singles', 'EPs & Singles'],
    ['compilations_and_soundtracks', 'Compilations & Soundtracks'],
    ['appears_on', 'Appears On'],
  ]
  let form = $state<'edit' | 'enrich' | 'alias' | 'release' | null>(null)
  let alias = $state('')
  const close = () => (form = null)
</script>

<Loading of={page}>
  {#snippet children(artist)}
    <div class="row between">
      <div>
        <h1>{artist.name}</h1>
        {#if artist.disambiguation}<p class="muted">{artist.disambiguation}</p>{/if}
      </div>
      <div class="row">
        <button class="button small" onclick={() => (form = 'enrich')}>Enrich from catalog</button>
        <button class="button small" onclick={() => (form = 'edit')}>Edit</button>
        <Confirm
          label="Delete"
          title="Delete {artist.name}?"
          action={async () => {
            await client.deleteArtist(id)
            router.go('/', { replace: true })
          }}
        >
          The artist disappears from the library on all of your devices. Files are not deleted.
        </Confirm>
      </div>
    </div>
    <div class="row">
      <span class="muted">Also known as</span>
      {#each artist.aliases as { id, name } (id)}<span class="badge">{name}</span>{/each}
      <button class="button plain small" onclick={() => (form = 'alias')}>Add alias</button>
    </div>
    <div>
      <button class="button small" onclick={() => (form = 'release')}>Add album release</button>
    </div>
    {#each SECTIONS as [section, title] (section)}
      <AlbumList {title} albums={artist.discography[section]} artists={section === 'appears_on'} />
    {/each}
    {#if SECTIONS.every(([section]) => artist.discography[section].length === 0)}
      <p class="muted">
        No albums yet. <a href="/catalog?artist={encodeURIComponent(artist.name)}">
          Find some in the catalog
        </a>
      </p>
    {/if}
    {#if form === 'edit'}
      <ArtistForm {artist} onclose={close} onsaved={page.reload} />
    {:else if form === 'enrich'}
      <ArtistEnrichModal {id} onclose={close} onsaved={page.reload} />
    {:else if form === 'release'}
      <ReleaseForm
        artist={id}
        groups={artist.release_groups}
        onclose={close}
        onsaved={page.reload}
      />
    {:else if form === 'alias'}
      <FormModal
        title="Add alias"
        onclose={close}
        action={async () => {
          await client.addArtistAlias(id, alias)
          alias = ''
          await page.reload()
        }}
      >
        <label class="field"><span>Name</span><input bind:value={alias} required /></label>
      </FormModal>
    {/if}
  {/snippet}
</Loading>
