<script lang="ts">
  import Loading from '../components/Loading.svelte'
  import ApiTokens from '../components/settings/ApiTokens.svelte'
  import Appearance from '../components/settings/Appearance.svelte'
  import Catalogs from '../components/settings/Catalogs.svelte'
  import DanglingFiles from '../components/settings/DanglingFiles.svelte'
  import General from '../components/settings/General.svelte'
  import GitHub from '../components/settings/GitHub.svelte'
  import Network from '../components/settings/Network.svelte'
  import Playback from '../components/settings/Playback.svelte'
  import RemoteServer from '../components/settings/RemoteServer.svelte'
  import Server from '../components/settings/Server.svelte'
  import SyncedNote from '../components/settings/SyncedNote.svelte'
  import Updates from '../components/settings/Updates.svelte'
  import Volumes from '../components/settings/Volumes.svelte'
  import type { Config, ConfigView } from '../lib/client'
  import { configPatch, isEmpty } from '../lib/config/patch'
  import { isSynced } from '../lib/config/synced'
  import { useClient } from '../lib/context'
  import { Action, Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'

  const TABS = [
    'General',
    'Network',
    'Catalogs',
    'Storage',
    'Playback',
    'Server',
    'GitHub',
    'Appearance',
    'Updates',
  ] as const
  const REFRESH_MS = 5000
  const client = useClient()
  const tabs = TABS.filter((name) => name !== 'Updates' || client.capabilities.supportsUpdates)
  // Part of the address, so that links can open one.
  const choose = (name: string) => router.go(`/settings?tab=${name}`, { replace: true })
  let tab = $derived(tabs.find((name) => name === router.query('tab')) ?? 'General')
  let saved = $state.raw<ConfigView | null>(null)
  let form = $state<Config | null>(null)
  let message = $state<{ text: string; restart: boolean } | null>(null)
  const saving = new Action()
  const loaded = new Loader(async () => {
    const view = await client.getConfig()
    accept(view)
    return view
  })
  let patch = $derived(saved && form ? configPatch(saved.config, form) : {})

  function accept(view: ConfigView) {
    saved = view
    form = structuredClone(view.config)
  }

  /** Show what another device changed, unless there are changes to save. */
  async function refresh() {
    const before = saved
    const isIdle = () => saved === before && !saving.busy && isEmpty(patch)
    if (!before || !isIdle()) return
    // It is tried again soon, so a failure is not worth a message.
    const view = await client.getConfig().catch(() => null)
    if (view && isIdle() && JSON.stringify(view) !== JSON.stringify(before)) accept(view)
  }

  $effect(() => {
    const timer = setInterval(() => void refresh(), REFRESH_MS)
    return () => clearInterval(timer)
  })

  async function save(event: SubmitEvent) {
    event.preventDefault()
    message = null
    await saving.run(async () => {
      const change = await client.patchConfig($state.snapshot(patch))
      accept(change)
      message = {
        text: 'Saved.',
        restart: change.restart_required,
      }
    })
  }

  function reset() {
    if (saved) accept(saved)
    saving.error = null
  }
</script>

<h1>Settings</h1>
<Loading of={loaded}>
  {#snippet children()}
    {#if saved && saved.warnings.length > 0}
      <div class="notice warning" role="alert">
        <strong>Some settings are ignored</strong>
        <ul>
          {#each saved.warnings as warning (warning.key)}
            <li>
              <span class="mono">{warning.key}</span>:
              {warning.kind === 'invalid_value' ? warning.reason : 'unknown setting'}
            </li>
          {/each}
        </ul>
      </div>
    {/if}
    {#if message}
      <div class={['notice', message.restart ? 'warning' : 'success']}>
        <p role="status">
          {message.text}
          {#if message.restart}
            Restart DSOT to use everything: changes to the device name, logging, the network, the
            server and the data folder only count from the next start. Catalogs, storages, GitHub
            and automatic syncs are already in use.
          {/if}
        </p>
      </div>
    {/if}
    <div class="tabs" role="tablist">
      {#each tabs as name (name)}
        <button role="tab" type="button" aria-selected={tab === name} onclick={() => choose(name)}>
          {name}
        </button>
      {/each}
    </div>
    {#if tab === 'Appearance'}
      <Appearance />
    {:else if tab === 'Updates'}
      <Updates />
    {:else if form && saved}
      <form class="stack" onsubmit={save}>
        {#if isSynced(tab)}
          <SyncedNote {tab} overridden={saved.env_overridden_keys} />
        {/if}
        {#if tab === 'General'}
          <General bind:config={form} />
        {:else if tab === 'Network'}
          <Network bind:config={form} />
        {:else if tab === 'Catalogs'}
          <Catalogs bind:config={form} />
        {:else if tab === 'Storage'}
          <Volumes bind:config={form} saved={saved.config} />
        {:else if tab === 'Playback'}
          <Playback bind:config={form} />
        {:else if tab === 'GitHub'}
          <GitHub bind:config={form} />
        {:else}
          <Server bind:config={form} />
        {/if}
        {#if saving.error}<p class="notice error" role="alert">{saving.error}</p>{/if}
        <div class="row">
          <button class="button primary" disabled={saving.busy || isEmpty(patch)}>Save</button>
          <button class="button" type="button" disabled={isEmpty(patch)} onclick={reset}>
            Discard changes
          </button>
          {#if saved.config_path && !isSynced(tab)}<span class="mono muted">
              {saved.config_path}
            </span>{/if}
        </div>
      </form>
      {#if tab === 'Storage'}<DanglingFiles />{/if}
      {#if tab === 'Server'}
        {#if client.capabilities.supportsAuth}<ApiTokens />{/if}
        {#if client.capabilities.canOpenRemoteServer}<RemoteServer />{/if}
      {/if}
    {/if}
  {/snippet}
</Loading>
