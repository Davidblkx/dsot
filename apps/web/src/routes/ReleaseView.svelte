<script lang="ts">
  import Confirm from '../components/Confirm.svelte'
  import FormModal from '../components/FormModal.svelte'
  import Loading from '../components/Loading.svelte'
  import TrackList from '../components/TrackList.svelte'
  import type { TrackDetails } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional, providerName } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  let { id }: { id: string } = $props()
  const client = useClient()
  const release = new Loader(() => client.getRelease(id))
  const removal = new Action()
  let adding = $state(false)
  let track = $state({ title: '', disc: 1, position: 1, length: '' })

  function openForm(tracks: TrackDetails[]) {
    const last = tracks.at(-1)
    track = {
      title: '',
      disc: last?.disc_number ?? 1,
      position: (last?.position ?? 0) + 1,
      length: '',
    }
    adding = true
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
    <dl class="row">
      {#each [['Date', shown.release_date], ['Format', shown.format], ['Label', shown.label], ['Barcode', shown.barcode], ['MusicBrainz', shown.mbid], ...shown.external_ids.map( (external) => [providerName(external.provider), external.external_id] )] as [name, value], index (index)}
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
    <TrackList tracks={shown.tracks} onremove={removeTrack} />
  {/snippet}
</Loading>
{#if adding}
  <FormModal title="Add track" onclose={() => (adding = false)} action={addTrack}>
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
