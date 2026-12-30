<script lang="ts">
  import Loading from '../components/Loading.svelte'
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
  }

  function groups(found: SearchResults): { name: string; hits: Hit[] }[] {
    // Tracks often have another title than their recording.
    const known = new Set(found.recordings.map((recording) => recording.id))
    const tracks = found.tracks.filter((track) => !known.has(track.recording_id))
    const all = [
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
        name: 'Release groups',
        hits: found.release_groups.map((group) => ({
          id: group.id,
          href: `/artists/${group.artist_id}`,
          title: group.title,
          note: group.primary_type,
        })),
      },
      {
        name: 'Releases',
        hits: found.releases.map((release) => ({
          id: release.id,
          href: `/releases/${release.id}`,
          title: release.title,
          note: [release.release_date, release.format].filter(Boolean).join(' · '),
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
          })),
          ...tracks.map((track) => ({
            id: track.id,
            href: `/releases/${track.release_id}`,
            title: track.title,
            note: `track ${track.position}`,
          })),
        ],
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
      <p class="muted">Type in the search field to find artists, releases and recordings.</p>
    {:else}
      {#each groups(found) as { name, hits } (name)}
        <section class="stack tight">
          <h2>{name}</h2>
          <ul class="list">
            {#each hits as hit (hit.id)}
              <li>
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
