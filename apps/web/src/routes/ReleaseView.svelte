<script lang="ts">
  import AlbumCredits from '../components/AlbumCredits.svelte'
  import AlbumForm from '../components/AlbumForm.svelte'
  import Confirm from '../components/Confirm.svelte'
  import EditionList from '../components/EditionList.svelte'
  import FormModal from '../components/FormModal.svelte'
  import Loading from '../components/Loading.svelte'
  import QueueActions from '../components/QueueActions.svelte'
  import TrackList from '../components/TrackList.svelte'
  import VirtualEditionModal from '../components/VirtualEditionModal.svelte'
  import { editionName } from '../lib/albums'
  import type { TrackDetails } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional, providerName } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import { player } from '../lib/stores/player.svelte'
  import { router } from '../lib/stores/router.svelte'

  let { id }: { id: string } = $props()
  const client = useClient()
  const release = new Loader(() => client.getRelease(id))
  const removal = new Action()
  let form = $state<'track' | 'album' | 'edition' | null>(null)
  const close = () => (form = null)
  let track = $state({ title: '', disc: 1, position: 1, length: '' })

  function openForm(tracks: TrackDetails[]) {
    const last = tracks.at(-1)
    track = {
      title: '',
      disc: last?.disc_number ?? 1,
      position: (last?.position ?? 0) + 1,
      length: '',
    }
    form = 'track'
  }

  function milliseconds(length: string): number | undefined {
    if (optional(length) === undefined) return undefined
    const [minutes = 0, seconds = 0] = length.split(':').map(Number)
    return (minutes * 60 + seconds) * 1000
  }

  async function addTrack() {
    const recording = await client.createRecording({
      title: track.title,
      artist_id: release.value?.artist?.id,
      duration_ms: milliseconds(track.length),
    })
    await client.createTrack({
      release_id: id,
      recording_id: recording.id,
      disc_number: track.disc,
      position: track.position,
    })
    await release.reload()
  }

  async function removeTrack({ id }: TrackDetails) {
    await removal.run(async () => {
      await client.deleteTrack(id)
      await release.reload()
    })
  }
</script>

<Loading of={release}>
  {#snippet children(shown)}
    <div class="row between">
      <div>
        <h1>{shown.title}</h1>
        {#if shown.artist}
          <a href="/artists/{shown.artist.id}">{shown.artist.name}</a>
        {/if}
      </div>
      <div class="row">
        {#if shown.tracks.some((track) => track.playable_asset_id !== null)}
          <button
            class="button primary small"
            onclick={() => player.start({ release_id: id }, shown.title)}
          >
            Play album
          </button>
        {/if}
        {#if shown.tracks.length > 0}
          <QueueActions
            title={shown.title}
            recordings={shown.tracks.map((track) => track.recording_id)}
          />
        {/if}
        {#if shown.release_group}
          <button class="button small" onclick={() => (form = 'album')}>Edit album</button>
        {/if}
        {#if shown.derived_from_release_id === null && shown.release_group}
          <button class="button small" onclick={() => (form = 'edition')}>
            Create edition from catalog
          </button>
        {/if}
        <Confirm
          label="Delete"
          title="Delete {shown.title}?"
          action={async () => {
            await client.deleteRelease(id)
            router.go(shown.artist ? `/artists/${shown.artist.id}` : '/', { replace: true })
          }}
        >
          The release disappears from the library on all of your devices. Files are not deleted.
        </Confirm>
      </div>
    </div>
    {#if shown.derived_from_release_id !== null}
      <p class="row">
        <span class="badge info">Virtual edition</span>
        <span class="muted">
          {#if shown.derived_from}
            Plays the files of
            <a href="/releases/{shown.derived_from.id}">
              {shown.derived_from.title} ({editionName(shown.derived_from)})
            </a>. Create more editions there.
          {:else}
            The release it was created from was deleted.
          {/if}
        </span>
      </p>
    {/if}
    {#if shown.release_group}
      <AlbumCredits
        album={shown.release_group}
        composers={shown.composers}
        contributors={shown.contributors}
      />
      {#if shown.editions.length > 1}
        <EditionList
          album={shown.release_group}
          editions={shown.editions}
          current={id}
          onchange={release.reload}
        />
      {/if}
    {/if}
    <dl class="row">
      {#each [['Date', shown.release_date], ['Country', shown.country], ['Format', shown.format], ['Label', shown.label], ['Barcode', shown.barcode], ['MusicBrainz', shown.mbid], ...shown.external_ids.map( (external) => [providerName(external.provider), external.external_id] )] as [name, value], index (index)}
        {#if value}
          <div>
            <dt class="muted small">{name}</dt>
            <dd class={{ mono: name === 'MusicBrainz' }}>{value}</dd>
          </div>
        {/if}
      {/each}
    </dl>
    <div class="row between">
      <h2>Tracks</h2>
      <button class="button small" onclick={() => openForm(shown.tracks)}>Add track</button>
    </div>
    {#if removal.error}<p class="notice error" role="alert">{removal.error}</p>{/if}
    <TrackList release={shown} onremove={removeTrack} />
    {#if form === 'album' && shown.release_group}
      <AlbumForm
        album={shown.release_group}
        composers={shown.composers}
        contributors={shown.contributors}
        onclose={close}
        onsaved={release.reload}
      />
    {:else if form === 'edition'}
      <VirtualEditionModal
        source={id}
        onclose={close}
        oncreated={(created) => {
          close()
          router.go(`/releases/${created.id}`)
        }}
      />
    {/if}
  {/snippet}
</Loading>
{#if form === 'track'}
  <FormModal title="Add track" onclose={close} action={addTrack}>
    <label class="field"><span>Title</span><input bind:value={track.title} required /></label>
    <div class="fields">
      <label class="field">
        <span>Disc</span><input type="number" min="1" bind:value={track.disc} required />
      </label>
      <label class="field">
        <span>Position</span><input type="number" min="1" bind:value={track.position} required />
      </label>
      <label class="field">
        <span>Length</span>
        <input bind:value={track.length} placeholder="3:45" pattern="\d+:\d\d" />
      </label>
    </div>
  </FormModal>
{/if}

<style>
  dl {
    gap: var(--space-3) var(--space-8);
  }
</style>
