<script lang="ts">
  import { onMount, type Snippet } from 'svelte'

  import { useClient } from '../lib/context'
  import type { AuthStore } from '../lib/stores/auth.svelte'
  import { activity } from '../lib/stores/activity.svelte'
  import { inboxCount } from '../lib/stores/inbox.svelte'
  import { notice } from '../lib/stores/notice.svelte'
  import { player } from '../lib/stores/player.svelte'
  import { router } from '../lib/stores/router.svelte'
  import { updater } from '../lib/stores/updater.svelte'
  import ActivityModal from './ActivityModal.svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import PlayerBar from './PlayerBar.svelte'
  import ReportIssueModal from './ReportIssueModal.svelte'
  import SearchBar from './SearchBar.svelte'
  import UpdateBanner from './UpdateBanner.svelte'

  let { auth, children }: { auth: AuthStore; children: Snippet } = $props()
  const client = useClient()

  const PAGES: { path: string; icon: IconName; label: string }[] = [
    { path: '/', icon: 'library', label: 'Library' },
    { path: '/playlists', icon: 'playlist', label: 'Playlists' },
    { path: '/queues', icon: 'queue', label: 'Queues' },
    { path: '/catalog', icon: 'catalog', label: 'Catalog' },
    { path: '/inbox', icon: 'inbox', label: 'Inbox' },
    { path: '/storage', icon: 'storage', label: 'Storage' },
    { path: '/devices', icon: 'devices', label: 'Devices' },
    { path: '/settings', icon: 'settings', label: 'Settings' },
  ]
  let version = $derived(auth.health?.cli_version ?? auth.health?.core_version)
  const LIBRARY = ['artists', 'albums', 'composers', 'releases', 'recordings', undefined]
  let reporting = $state(false)
  let showsActivity = $state(false)
  let collapsed = $state(localStorage.getItem('dsot.sidebar') === 'collapsed')

  function toggle() {
    collapsed = !collapsed
    localStorage.setItem('dsot.sidebar', collapsed ? 'collapsed' : 'open')
  }

  function isCurrent(path: string): boolean {
    const [first] = router.segments
    return path === '/' ? LIBRARY.includes(first) : path === `/${first}`
  }

  $effect(() => void inboxCount.refresh(client))
  onMount(() => activity.watch(client))
  onMount(() => player.connect(client))
  onMount(() => void updater.checkOnStartup(client))
</script>

<a class="skip" href="#content" target="_self">Skip to content</a>
<div class={['shell', { collapsed }]}>
  <aside>
    <div class="brand">
      <button class="button plain" onclick={toggle} aria-expanded={!collapsed} title="Menu">
        <Icon name="menu" /><span class="visually-hidden">Toggle labels</span>
      </button>
      <strong class="label">DSOT</strong>
    </div>
    <nav aria-label="Main">
      {#each PAGES as { path, icon, label } (path)}
        <a href={path} aria-current={isCurrent(path) ? 'page' : undefined} title={label}>
          <Icon name={icon} />
          <span class="label">{label}</span>
          {#if path === '/inbox' && inboxCount.pending > 0}
            <span class="count" aria-label="{inboxCount.pending} pending">
              {inboxCount.pending}
            </span>
          {/if}
        </a>
      {/each}
    </nav>
    <footer>
      <button class="button plain small" onclick={() => (reporting = true)} title="Report an issue">
        <Icon name="report" /><span class="label">Report</span>
      </button>
      <span class="label muted small">{auth.health?.device_name}</span>
      {#if version}<span class="label muted small" title="Version of DSOT">v{version}</span>{/if}
      {#if client.capabilities.supportsAuth && auth.health?.auth_required}
        <button class="button plain small" onclick={() => auth.logout()} title="Log out">
          <Icon name="logout" /><span class="label">Log out</span>
        </button>
      {/if}
    </footer>
  </aside>
  <div class="page">
    <header>
      <SearchBar />
      <button
        class="button plain activity"
        onclick={() => (showsActivity = true)}
        aria-label={activity.running.length > 0
          ? `Activity, ${activity.running.length} running`
          : 'Activity'}
        title="Activity"
      >
        <Icon name="activity" />
        {#if activity.running.length > 0}
          <span class="count" aria-hidden="true">{activity.running.length}</span>
        {/if}
      </button>
      <button
        class="button plain narrow"
        onclick={() => (reporting = true)}
        aria-label="Report an issue"
        title="Report an issue"
      >
        <Icon name="report" />
      </button>
      {#if client.capabilities.supportsAuth && auth.health?.auth_required}
        <button
          class="button plain narrow"
          onclick={() => auth.logout()}
          aria-label="Log out"
          title="Log out"
        >
          <Icon name="logout" />
        </button>
      {/if}
    </header>
    <UpdateBanner />
    <main id="content" tabindex="-1" class={['stack', { wide: router.path === '/' }]}>
      {@render children()}
    </main>
    <p class={['toast', { shown: notice.text !== '' }]} role="status" aria-label="Notice">
      {notice.text}
    </p>
    {#if player.snapshot.status !== 'idle'}<PlayerBar />{/if}
  </div>
</div>
{#if showsActivity}<ActivityModal onclose={() => (showsActivity = false)} />{/if}
{#if reporting}<ReportIssueModal onclose={() => (reporting = false)} />{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 216px minmax(0, 1fr);
    min-height: 100dvh;
  }

  .shell.collapsed {
    grid-template-columns: 68px minmax(0, 1fr);
  }

  .collapsed aside .label {
    display: none;
  }

  aside {
    position: sticky;
    top: 0;
    height: 100dvh;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-3);
    background: var(--color-surface);
    border-right: 1px solid var(--color-border);
  }

  .page {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--font-size-md);
    letter-spacing: 0.08em;
  }

  .brand .button {
    padding: var(--space-2) var(--space-3);
  }

  nav {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  nav a {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 42px;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    color: var(--color-text-secondary);
  }

  nav a:hover {
    color: var(--color-text-primary);
  }

  nav a[aria-current] {
    background: var(--color-surface-elevated);
    color: var(--color-accent);
  }

  .count {
    margin-left: auto;
    padding: 0 6px;
    background: var(--color-accent);
    color: var(--color-on-accent);
    border-radius: var(--radius-full);
    font-size: var(--font-size-xs);
    font-weight: 650;
  }

  .collapsed .count {
    position: absolute;
    top: 2px;
    right: 2px;
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    padding-left: var(--space-3);
    overflow-wrap: anywhere;
  }

  .collapsed footer {
    padding: 0;
  }

  header {
    position: sticky;
    top: 0;
    z-index: 2;
    display: flex;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-6);
    background: var(--color-bg);
    border-bottom: 1px solid var(--color-border);
  }

  .narrow {
    display: none;
  }

  .activity {
    position: relative;
    padding: var(--space-2);
  }

  .activity .count {
    position: absolute;
    top: 0;
    right: 0;
  }

  main {
    flex: 1;
    width: 100%;
    max-width: 1120px;
    margin-inline: auto;
    padding: var(--space-6);
    outline: none;
  }

  main.wide {
    max-width: 1800px;
  }

  .toast {
    position: sticky;
    bottom: calc(var(--bottom, 0px) + var(--space-4));
    z-index: 2;
    align-self: center;
  }

  .toast.shown {
    padding: var(--space-2) var(--space-4);
    background: var(--color-surface-elevated);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-full);
    box-shadow: var(--elevation-overlay);
  }

  .skip {
    position: fixed;
    top: -100px;
    left: var(--space-3);
    z-index: 10;
    padding: var(--space-2) var(--space-3);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }

  .skip:focus {
    top: var(--space-3);
  }

  /* The breakpoints of docs/design/tokens.json; variables do not work here. */
  @media (max-width: 1023px) and (min-width: 640px) {
    .shell:not(.collapsed) {
      grid-template-columns: 184px minmax(0, 1fr);
    }
  }

  @media (max-width: 639px) {
    .shell,
    .shell.collapsed {
      display: block;
    }

    aside {
      position: fixed;
      inset: auto 0 0;
      z-index: 3;
      height: auto;
      padding: var(--space-1) var(--space-1) max(var(--space-1), env(safe-area-inset-bottom));
      border-right: 0;
      border-top: 1px solid var(--color-border);
    }

    .brand,
    footer {
      display: none;
    }

    nav {
      flex-direction: row;
      gap: 0;
    }

    nav a {
      flex: 1;
      min-width: 0;
      flex-direction: column;
      justify-content: center;
      gap: 2px;
      min-height: 52px;
      padding: var(--space-1) 0;
      font-size: 11px;
    }

    .collapsed aside nav .label {
      display: inline;
    }

    nav .count {
      position: absolute;
      top: 2px;
      left: calc(50% + 6px);
      margin: 0;
    }

    .narrow {
      display: inline-flex;
      padding: var(--space-2);
    }

    header {
      padding: var(--space-2) var(--space-4);
    }

    /* As high as the navigation, which covers the end of the page. */
    .page {
      --bottom: calc(57px + max(var(--space-1), env(safe-area-inset-bottom)));
      min-height: 100dvh;
      padding-bottom: var(--bottom);
    }

    main {
      padding: var(--space-4) var(--space-4) var(--space-6);
    }
  }
</style>
