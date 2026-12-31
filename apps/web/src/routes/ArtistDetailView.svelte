<script lang="ts">
  import ArtistEnrichModal from '../components/ArtistEnrichModal.svelte'
  import ArtistForm from '../components/ArtistForm.svelte'
  import Confirm from '../components/Confirm.svelte'
  import FormModal from '../components/FormModal.svelte'
  import Loading from '../components/Loading.svelte'
  import ReleaseCard from '../components/ReleaseCard.svelte'
  import ReleaseForm from '../components/ReleaseForm.svelte'
  import { useClient } from '../lib/context'
  import { Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  let { id }: { id: string } = $props()
  const client = useClient()
  const page = new Loader(async () => {
    const [artist, releases] = await Promise.all([
      client.getArtist(id),
      client.listReleases({ artist: id }),
    ])
    return { artist, releases }
  })
  let form = $state<'edit' | 'enrich' | 'alias' | 'release' | null>(null)
  let alias = $state('')
  const close = () => (form = null)
</script>

<Loading of={page}>
  {#snippet children({ artist, releases })}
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
    <div class="row between">
      <h2>Releases</h2>
      <button class="button small" onclick={() => (form = 'release')}>Add release</button>
    </div>
    {#each artist.release_groups as group (group.id)}
      {const own = $derived(releases.filter((release) => release.release_group_id === group.id))}
      <section class="stack tight" aria-label={group.title}>
        <div class="row">
          <h3 class="grow">{group.title} <span class="badge">{group.primary_type}</span></h3>
          {#if own.length === 0}
            <Confirm
              label="Delete"
              title="Delete {group.title}?"
              action={async () => {
                await client.deleteReleaseGroup(group.id)
                await page.reload()
              }}
            >
              This release group has no releases.
            </Confirm>
          {/if}
        </div>
        {#each own as release (release.id)}<ReleaseCard {release} />{/each}
      </section>
    {:else}
      <p class="muted">
        No releases yet. <a href="/catalog?artist={encodeURIComponent(artist.name)}">
          Find some in the catalog
        </a>
      </p>
    {/each}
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
