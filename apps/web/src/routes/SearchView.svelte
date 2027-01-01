<script lang="ts">
  import Loading from '../components/Loading.svelte'
  import PlayButton from '../components/PlayButton.svelte'
  import { openAlbum, releaseFacts, typeName } from '../lib/albums'
  import type { SearchResults } from '../lib/client'
  import { useClient } from '../lib/context'
  import { duration } from '../lib/format'
  import { Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  const client = useClient()
  let q = $derived(router.query('q'))
  const results = new Loader(async () => (q === '' ? null : await client.search(q)))

  interface Hit {
    id: string
    href: string
    title: string
    note: string | null
    /** The recording to play, if it has a file. */
    recording?: string
  }

  function groups(found: SearchResults): { name: string; hits: Hit[] }[] {
    // Tracks often have another title than their recording.
    const known = new Set(found.recordings.map((recording) => recording.id))
    const tracks = found.tracks.filter((track) => !known.has(track.recording_id))
    const playable = new Set(found.playable_recordings)
    const ifPlayable = (id: string) => (playable.has(id) ? id : undefined)
    const all: { name: string; hits: Hit[] }[] = [
      {
        name: 'Artists',
        hits: found.artists.map((artist) => ({
          id: artist.id,
          href: `/artists/${artist.id}`,
          title: artist.name,
          note: artist.disambiguation,
        })),
      },
      {
        name: 'Composers',
        hits: found.composers.map((composer) => ({
          id: composer.id,
          href: `/composers/${composer.id}`,
          title: composer.name,
          note: composer.disambiguation,
        })),
      },
      {
        name: 'Albums',
        hits: found.release_groups.map((group) => ({
          id: group.id,
          href: openAlbum(group),
          title: group.title,
          note: [typeName(group.primary_type), group.first_release_year]
            .filter(Boolean)
            .join(' · '),
        })),
      },
      {
        name: 'Album releases',
        hits: found.releases.map((release) => ({
          id: release.id,
          href: `/releases/${release.id}`,
          title: release.title,
          note: releaseFacts(release),
        })),
      },
      {
        name: 'Recordings',
        hits: [
          ...found.recordings.map((recording) => ({
            id: recording.id,
            href: `/recordings/${recording.id}`,
            title: recording.title,
            note: recording.duration_ms === null ? null : duration(recording.duration_ms),
            recording: ifPlayable(recording.id),
          })),
          ...tracks.map((track) => ({
            id: track.id,
            href: `/releases/${track.release_id}`,
            title: track.title,
            note: `track ${track.position}`,
            recording: ifPlayable(track.recording_id),
          })),
        ],
      },
      {
        name: 'Playlists',
        hits: found.playlists.map((playlist) => ({
          id: playlist.id,
          href: `/playlists/${playlist.id}`,
          title: playlist.name,
          note: playlist.description,
        })),
      },
      {
        name: 'Inbox',
        hits: found.inbox_items.map((item) => ({
          id: item.id,
          href: `/inbox?status=${item.status}`,
          title: item.content,
          note: item.status,
        })),
      },
    ]
    return all.filter((group) => group.hits.length > 0)
  }
</script>

<h1>Search</h1>
<Loading of={results}>
  {#snippet children(found)}
    {#if found === null}
      <p class="muted">
        Type in the search field to find artists, composers, albums, recordings and playlists.
      </p>
    {:else}
      {#each groups(found) as { name, hits } (name)}
        <section class="stack tight">
          <h2>{name}</h2>
          <ul class="list">
            {#each hits as hit (hit.id)}
              <li>
                {#if hit.recording}
                  <span class="play">
                    <PlayButton recording={hit.recording} title={hit.title} />
                  </span>
                {/if}
                <a class="item" href={hit.href}>
                  {hit.title}
                  {#if hit.note}<span class="muted small">{hit.note}</span>{/if}
                </a>
              </li>
            {/each}
          </ul>
        </section>
      {:else}
        <p class="muted">
          Nothing in the library matches “{q}”.
          <a href="/catalog?q={encodeURIComponent(q)}">Search the online catalogs</a>
        </p>
      {/each}
    {/if}
  {/snippet}
</Loading>

<style>
  .play {
    padding-left: var(--space-2);
  }
</style>
