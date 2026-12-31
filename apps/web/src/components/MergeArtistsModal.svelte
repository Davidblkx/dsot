<script lang="ts">
  import type { ArtistSummary, Id, MergeArtistsReport } from '../lib/client'
  import { useClient } from '../lib/context'
  import { plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'
  import Loading from './Loading.svelte'
  import Modal from './Modal.svelte'

  interface Props {
    /** The first one is suggested to stay. */
    artists: ArtistSummary[]
    onclose: () => void
    onmerged: (report: MergeArtistsReport) => void
  }
  let { artists, onclose, onmerged }: Props = $props()
  const client = useClient()
  const merging = new Action()
  const details = new Loader(() => Promise.all(artists.map(({ id }) => client.getArtist(id))))
  // svelte-ignore state_referenced_locally
  let included = $state<Record<Id, boolean>>(
    Object.fromEntries(artists.map(({ id }) => [id, true])),
  )
  // svelte-ignore state_referenced_locally
  let target = $state(artists[0]?.id)
  let chosen = $derived(artists.filter(({ id }) => included[id]))
  let primary = $derived(chosen.find(({ id }) => id === target))
  let releases = $derived(chosen.reduce((sum, artist) => sum + artist.release_count, 0))
  let isReady = $derived(primary !== undefined && chosen.length > 1)

  /** Names that the remaining artist does not have yet. */
  let aliases = $derived.by(() => {
    const all = details.value ?? []
    const own = all.find(({ id }) => id === target)
    if (!own) return []
    const known = new Set([own.name, ...own.aliases.map(({ name }) => name)].map(folded))
    const others = all.filter(({ id }) => id !== target && included[id])
    const names = others.flatMap((other) => [other.name, ...other.aliases.map((a) => a.name)])
    return names.filter((name) => !known.has(folded(name)) && known.add(folded(name)))
  })

  function folded(name: string): string {
    return name.trim().toLowerCase()
  }

  async function merge() {
    const target_id = primary?.id
    if (!isReady || target_id === undefined) return
    const source_ids = chosen.map(({ id }) => id).filter((id) => id !== target_id)
    let report: MergeArtistsReport | undefined
    const worked = await merging.run(async () => {
      report = await client.mergeArtists({ target_id, source_ids })
    })
    if (worked && report) onmerged(report)
  }
</script>

<Modal title="Merge artists" {onclose}>
  <p class="muted">Choose the artist that stays, and untick those that are somebody else.</p>
  <ul class="list">
    {#each artists as artist (artist.id)}
      <li>
        <label class="row">
          <input
            type="checkbox"
            bind:checked={included[artist.id]}
            aria-label="Include {artist.name}"
          />
        </label>
        <label class="row grow">
          <input
            type="radio"
            name="primary"
            value={artist.id}
            bind:group={target}
            disabled={!included[artist.id]}
            aria-label="Keep {artist.name}"
          />
          <span>{artist.name}</span>
          {#if artist.disambiguation}
            <span class="muted small">{artist.disambiguation}</span>
          {/if}
        </label>
        <span class="muted small">{plural(artist.release_count, 'release')}</span>
      </li>
    {/each}
  </ul>
  {#if primary && isReady}
    <section class="notice" aria-label="Result">
      <p><strong>{primary.name}</strong> will have {plural(releases, 'release')}.</p>
      <Loading of={details}>
        {#snippet children()}
          <p>
            {aliases.length > 0
              ? `New aliases: ${aliases.join(', ')}`
              : 'There are no new aliases.'}
          </p>
        {/snippet}
      </Loading>
    </section>
  {:else}
    <p class="muted">Choose at least two artists, and which one of them stays.</p>
  {/if}
  <p class="muted">
    This cannot be undone, and happens on all of your devices. Audio files on disk are not modified.
  </p>
  {#if merging.error}<p class="notice error" role="alert">{merging.error}</p>{/if}
  <div class="row">
    <button class="button primary" disabled={!isReady || merging.busy} onclick={merge}>
      {merging.busy ? 'Merging…' : 'Merge'}
    </button>
    <button class="button" onclick={onclose}>Cancel</button>
  </div>
</Modal>
