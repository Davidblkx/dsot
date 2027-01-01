<script lang="ts">
  import Confirm from '../components/Confirm.svelte'
  import Loading from '../components/Loading.svelte'
  import PlayButton from '../components/PlayButton.svelte'
  import QueueActions from '../components/QueueActions.svelte'
  import type { RecordingDetails } from '../lib/client'
  import { useClient } from '../lib/context'
  import { bytes, duration } from '../lib/format'
  import { Loader } from '../lib/loader.svelte'
  import { player } from '../lib/stores/player.svelte'

  let { id }: { id: string } = $props()
  const client = useClient()
  const page = new Loader(async () => {
    const [recording, files] = await Promise.all([
      client.getRecording(id),
      client.listFiles({ recording_id: id }),
    ])
    return { recording, files }
  })

  /** This file, not the best one. */
  function play(recording: RecordingDetails, asset: string, length: number | null) {
    const release = recording.releases[0]
    void player.playAsset({
      asset_id: asset,
      recording_id: recording.id,
      title: recording.title,
      artist: recording.artist?.name ?? null,
      release_id: release?.id ?? null,
      release_title: release?.title ?? null,
      duration_ms: length,
    })
  }
</script>

<Loading of={page}>
  {#snippet children({ recording, files })}
    <div class="row between">
      {#if recording.playable_asset_id}
        <PlayButton recording={recording.id} title={recording.title} />
      {/if}
      <div class="grow">
        <h1>{recording.title}</h1>
        {#if recording.artist}
          <a href="/artists/{recording.artist.id}">{recording.artist.name}</a>
        {/if}
        <span class="muted">{duration(recording.duration_ms)}</span>
      </div>
      <QueueActions title={recording.title} recordings={[recording.id]} />
      <Confirm
        label="Delete"
        title="Delete {recording.title}?"
        action={async () => {
          await client.deleteRecording(id)
          history.back()
        }}
      >
        The recording disappears from the library on all of your devices. Files are not deleted.
      </Confirm>
    </div>
    <h2>Released on</h2>
    <ul class="list">
      {#each recording.releases as release (release.id)}
        <li>
          <a class="item" href="/releases/{release.id}">
            {release.title} <span class="muted small">{release.release_date}</span>
          </a>
        </li>
      {:else}
        <li class="muted">On no release.</li>
      {/each}
    </ul>
    <h2>Files</h2>
    <ul class="list">
      {#each files as file (file.id)}
        <li>
          <PlayButton
            recording={recording.id}
            asset={file.id}
            title="the {file.codec} file"
            onplay={() => play(recording, file.id, file.duration_ms)}
          />
          <span class="badge">{file.codec}</span>
          <span>{bytes(file.byte_size)}</span>
          <span class="muted">
            {file.volumes.length > 0 ? file.volumes.join(', ') : 'not on this device'}
          </span>
        </li>
      {:else}
        <li class="muted">No files.</li>
      {/each}
    </ul>
  {/snippet}
</Loading>
