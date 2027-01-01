<script lang="ts">
  import type { Component } from 'svelte'

  import AppShell from './components/AppShell.svelte'
  import type { DsotClient } from './lib/client'
  import { provideClient } from './lib/context'
  import type { AuthStore } from './lib/stores/auth.svelte'
  import { router } from './lib/stores/router.svelte'
  import { theme } from './lib/stores/theme.svelte'
  import AlbumView from './routes/AlbumView.svelte'
  import ArtistAggregatorView from './routes/ArtistAggregatorView.svelte'
  import ArtistDetailView from './routes/ArtistDetailView.svelte'
  import CatalogView from './routes/CatalogView.svelte'
  import ComposerDetailView from './routes/ComposerDetailView.svelte'
  import DevicesView from './routes/DevicesView.svelte'
  import InboxView from './routes/InboxView.svelte'
  import LibraryView from './routes/LibraryView.svelte'
  import LoginView from './routes/LoginView.svelte'
  import PlaylistDetailView from './routes/PlaylistDetailView.svelte'
  import PlaylistsView from './routes/PlaylistsView.svelte'
  import QueuesView from './routes/QueuesView.svelte'
  import RecordingView from './routes/RecordingView.svelte'
  import ReleaseView from './routes/ReleaseView.svelte'
  import SearchView from './routes/SearchView.svelte'
  import SettingsView from './routes/SettingsView.svelte'
  import SetupView from './routes/SetupView.svelte'
  import StorageView from './routes/StorageView.svelte'

  let { client, auth }: { client: DsotClient; auth: AuthStore } = $props()
  // svelte-ignore state_referenced_locally
  provideClient(client)

  const pages: Record<string, Component> = {
    '': LibraryView,
    'artists/aggregate': ArtistAggregatorView,
    playlists: PlaylistsView,
    queues: QueuesView,
    search: SearchView,
    catalog: CatalogView,
    inbox: InboxView,
    storage: StorageView,
    devices: DevicesView,
    settings: SettingsView,
  }
  const details: Record<string, Component<{ id: string }>> = {
    artists: ArtistDetailView,
    albums: AlbumView,
    composers: ComposerDetailView,
    playlists: PlaylistDetailView,
    releases: ReleaseView,
    recordings: RecordingView,
  }
  let page = $derived(router.segments[0] ?? '')
  let id = $derived(router.segments[1])
  let Page = $derived(pages[router.segments.join('/')])
  let Details = $derived(details[page])

  $effect(() => {
    document.documentElement.dataset.theme = theme.resolved
  })
  $effect(() => void auth.refresh())
</script>

<svelte:document onclick={router.onclick} />

{#if auth.phase === 'loading'}
  <p class="center muted" role="status">Loading…</p>
{:else if auth.phase === 'error'}
  <div class="center stack tight">
    <h1>DSOT does not answer</h1>
    <p class="muted">{auth.error}</p>
    <button class="button" onclick={() => auth.refresh()}>Try again</button>
  </div>
{:else if auth.phase === 'setup'}
  <SetupView {auth} />
{:else if auth.phase === 'login'}
  <LoginView {auth} />
{:else}
  <AppShell {auth}>
    {#if Page}
      <Page />
    {:else if Details && id !== undefined}
      {#key id}
        <Details {id} />
      {/key}
    {:else}
      <h1>Page not found</h1>
      <p class="muted">There is nothing at this address. <a href="/">Go to the library</a></p>
    {/if}
  </AppShell>
{/if}

<style>
  .center {
    min-height: 100dvh;
    display: grid;
    place-content: center;
    justify-items: center;
    padding: var(--space-4);
  }
</style>
