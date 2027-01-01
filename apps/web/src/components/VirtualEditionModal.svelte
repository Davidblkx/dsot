<script lang="ts">
  import type { EditionCandidate, Id, ReleaseDetails, VirtualEditionPreview } from '../lib/client'
  import { useClient } from '../lib/context'
  import { duration, plural, providerName } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import Loading from './Loading.svelte'
  import Modal from './Modal.svelte'

  interface Props {
    /** The release that has the files. */
    source: Id
    onclose: () => void
    oncreated: (release: ReleaseDetails) => void
  }
  let { source, onclose, oncreated }: Props = $props()
  const client = useClient()
  const report = new Loader(() => client.editionCandidates(source))
  const working = new Action()
  const COLORS = { exact: 'success', likely: 'warning', unmatched: 'error' }
  let preview = $state.raw<VirtualEditionPreview | null>(null)
  /** The recording of each track, or nothing. */
  let chosen = $state<string[]>([])
  let asDefault = $state(true)
  let missing = $derived(chosen.filter((id) => id === '').length)
  let hasDiscs = $derived(
    preview?.matches.some(({ catalog_track }) => catalog_track.disc_number > 1) ?? false,
  )

  const facts = (found: EditionCandidate) =>
    [
      found.track_count === null ? null : plural(found.track_count, 'track'),
      found.format,
      found.label,
      providerName(found.provider),
    ]
      .filter(Boolean)
      .join(' · ')

  const pick = (found: EditionCandidate) =>
    working.run(async () => {
      const loaded = await client.previewVirtualEdition(source, found.provider, found.external_id)
      chosen = loaded.matches.map((match) => match.suggested_recording_id ?? '')
      preview = loaded
    })

  /** How a track got its recording, and the color of that. */
  function origin(preview: VirtualEditionPreview, index: number): [string, string] {
    const match = preview.matches[index]
    if (chosen[index] === '') return ['unmatched', COLORS.unmatched]
    if (!match || chosen[index] !== match.suggested_recording_id) return ['chosen by you', 'info']
    return [match.confidence, COLORS[match.confidence]]
  }

  const create = ({ provider, catalog_release, matches }: VirtualEditionPreview) =>
    working.run(async () => {
      const { title, release_date, country, format, label, barcode, mbid, external_id } =
        catalog_release
      const tracks = matches.map(({ catalog_track: track }, index) => ({
        disc_number: track.disc_number,
        position: track.position,
        title: track.title,
        recording_id: chosen[index] || null,
        duration_ms: track.recording.duration_ms,
      }))
      const created = await client.createVirtualEdition(source, {
        ...{ title, release_date, country, format, label, barcode, mbid, provider, external_id },
        tracks,
        set_as_default: asDefault,
      })
      oncreated(created)
    })

  /** Each recording once, even if several tracks use it. */
  const recordings = (preview: VirtualEditionPreview) =>
    preview.source_tracks.filter(
      ({ recording_id }, index, all) =>
        all.findIndex((other) => other.recording_id === recording_id) === index,
    )
</script>

<Modal title="Create edition from catalog" {onclose}>
  {#if working.error}<p class="notice error" role="alert">{working.error}</p>{/if}
  {#if preview}
    {const edition = $derived(preview)}
    {const release = $derived(edition.catalog_release)}
    <div>
      <strong>{release.title}</strong>
      <p class="muted small">
        {[release.release_date, release.country, release.format, release.label]
          .filter(Boolean)
          .join(' · ')}
      </p>
    </div>
    <p class="muted">
      Choose what plays for each track. The audio files you have are used as they are, and nothing
      is copied.
    </p>
    {#if missing > 0}
      <p class="notice warning" role="status">
        {plural(missing, 'track')} of {edition.matches.length} cannot be played, unless you choose something
        for {missing === 1 ? 'it' : 'them'}.
      </p>
    {/if}
    <ol class="list">
      {#each edition.matches as { catalog_track: track }, index (index)}
        {const [label, color] = $derived(origin(edition, index))}
        <li class={{ unmatched: chosen[index] === '' }}>
          <span class="muted number">
            {hasDiscs ? `${track.disc_number}-` : ''}{track.position}
          </span>
          <span class="grow title">
            {track.title}
            <span class="muted small">{duration(track.recording.duration_ms)}</span>
          </span>
          <span class="badge {color}">{label}</span>
          <select bind:value={chosen[index]} aria-label="Plays for {track.title}">
            <option value="">Nothing</option>
            {#each recordings(edition) as own (own.recording_id)}
              <option value={own.recording_id}>
                {own.disc_number}-{own.position}
                {own.title} ({duration(own.duration_ms)})
              </option>
            {/each}
          </select>
        </li>
      {/each}
    </ol>
    <label class="check">
      <input type="checkbox" bind:checked={asDefault} />
      <span>Set as default edition for this album</span>
    </label>
    <div class="row">
      <button
        class="button primary"
        disabled={working.busy || edition.matches.length === 0}
        onclick={() => create(edition)}
      >
        {working.busy ? 'Creating…' : 'Create edition'}
      </button>
      <button class="button" disabled={working.busy} onclick={() => (preview = null)}>
        Back to the editions
      </button>
    </div>
  {:else}
    <p class="muted">
      Choose another release of this album, such as the original one. It is added with its own track
      list, and plays the files of this release.
    </p>
    <Loading of={report}>
      {#snippet children(found)}
        {#each found.problems as { provider, message } (provider)}
          <p class="notice warning">{providerName(provider)} did not answer: {message}</p>
        {/each}
        <ul class="list" aria-label="Editions in the catalogs">
          {#each found.candidates as candidate (`${candidate.provider}:${candidate.external_id}`)}
            <li>
              <span class="grow title">
                <strong>{candidate.release_date ?? 'No date'}</strong>
                {candidate.title}
                {#if candidate.country}<span class="badge">{candidate.country}</span>{/if}
                <span class="muted small facts">{facts(candidate)}</span>
              </span>
              {#if candidate.in_library}
                <span class="badge">In the library</span>
              {:else}
                <button
                  class="button small"
                  disabled={working.busy}
                  aria-label="Use {candidate.title} ({candidate.release_date ??
                    'no date'}) from {providerName(candidate.provider)}"
                  onclick={() => pick(candidate)}
                >
                  Use
                </button>
              {/if}
            </li>
          {:else}
            <li class="muted">The catalogs know no other release of this album.</li>
          {/each}
        </ul>
      {/snippet}
    </Loading>
  {/if}
</Modal>

<style>
  .title {
    min-width: 180px;
  }

  .facts {
    display: block;
  }

  .number {
    min-width: 2em;
    text-align: right;
  }

  .unmatched {
    box-shadow: inset 3px 0 var(--color-warning);
  }
</style>
