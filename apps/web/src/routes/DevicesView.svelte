<script lang="ts">
  import Confirm from '../components/Confirm.svelte'
  import Copy from '../components/Copy.svelte'
  import Loading from '../components/Loading.svelte'
  import Modal from '../components/Modal.svelte'
  import {
    ApiClientError,
    type LocalDataSummary,
    type NetworkSyncReport,
    type SyncOutcome,
  } from '../lib/client'
  import { useClient } from '../lib/context'
  import { moment, plural } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'

  const client = useClient()
  const devices = new Loader(() => client.listDevices())
  const inviting = new Action()
  const pairing = new Action()
  const syncing = new Action()
  let invitation = $state<string | null>(null)
  let ticket = $state('')
  let outcomes = $state.raw<SyncOutcome[]>([])
  let network = $state.raw<NetworkSyncReport | null>(null)
  /** What is lost by pairing, while asking whether that is fine. */
  let losing = $state.raw<LocalDataSummary | null>(null)
  const COUNTS: [keyof LocalDataSummary, string, string?][] = [
    ['artists', 'artist'],
    ['release_groups', 'release group'],
    ['releases', 'release'],
    ['recordings', 'recording'],
    ['inbox_items', 'inbox entry', 'inbox entries'],
    ['paired_devices', 'paired device'],
  ]

  const invite = () =>
    inviting.run(async () => {
      invitation = await client.createInvite()
    })

  const pair = (replace: boolean) =>
    pairing.run(async () => {
      try {
        const report = await client.pairDevice(ticket.trim(), replace)
        outcomes = [report.sync]
        network = null
      } catch (error) {
        if (!(error instanceof ApiClientError) || error.code !== 'library_not_empty') throw error
        losing = error.details as LocalDataSummary
        return
      }
      losing = null
      ticket = ''
      await devices.reload()
    })

  const sync = (target?: string) =>
    syncing.run(async () => {
      const report = await client.syncNow(target)
      outcomes = report.outcomes
      network = target === undefined ? report : null
      await devices.reload()
    })
</script>

<h1>Your DSOT network</h1>
<p class="muted">
  Your devices share one library. Changes spread by themselves while DSOT is open, and audio files
  are never deleted by a sync.
</p>
<Loading of={devices}>
  {#snippet children({ this: own, paired })}
    <section class="card" aria-label="This device">
      <div class="row">
        <h2>{own.name}</h2>
        <span class="badge">this device</span>
        {#if own.online}
          <span class="badge success">online</span>
        {:else}
          <span class="badge warning">offline</span>
        {/if}
      </div>
      <p class="mono muted">{own.endpoint_id}</p>
      {#if own.addresses.length > 0}<p class="mono muted">{own.addresses.join(' ')}</p>{/if}
      {#if !own.online}
        <p class="muted">
          Networking is turned off, so this device cannot pair or sync. Turn it on in the
          <a href="/settings">settings</a> and restart DSOT.
        </p>
      {/if}
    </section>
    {#if own.online}
      <div class="cards">
        <section class="card" aria-label="Invite">
          <h2>Invite another device</h2>
          <p class="muted">Make a ticket here and enter it on the other device. It works once.</p>
          {#if invitation}
            <Copy label="Pairing ticket" text={invitation} />
          {/if}
          <button class="button" disabled={inviting.busy} onclick={invite}>
            {invitation ? 'New ticket' : 'Create pairing ticket'}
          </button>
          {#if inviting.error}<p class="notice error" role="alert">{inviting.error}</p>{/if}
        </section>
        <form
          class="card"
          onsubmit={(event) => {
            event.preventDefault()
            void pair(false)
          }}
        >
          <h2>Join a network</h2>
          <p class="muted">This device gets the library of the one that made the ticket.</p>
          <label class="field">
            <span>Ticket of the other device</span>
            <textarea class="mono" rows="3" bind:value={ticket} required></textarea>
          </label>
          <button class="button" disabled={pairing.busy}>
            {pairing.busy ? 'Joining…' : 'Join network'}
          </button>
          {#if pairing.error}<p class="notice error" role="alert">{pairing.error}</p>{/if}
        </form>
      </div>
      {#if losing}
        {const counts = $derived(losing)}
        <Modal title="Replace the library on this device?" onclose={() => (losing = null)}>
          <p>
            To join the network, this device replaces its own library with that of the other device.
            This cannot be undone. It would lose:
          </p>
          <ul>
            {#each COUNTS.filter(([name]) => counts[name] > 0) as [name, one, many] (name)}
              <li>{plural(counts[name], one, many)}</li>
            {:else}
              <li>only traces of deleted entries</li>
            {/each}
          </ul>
          <p><strong>Your audio files on disk will not be deleted.</strong></p>
          <p class="muted">
            To keep this library instead, make the ticket here and enter it on the other device.
          </p>
          {#if pairing.error}<p class="notice error" role="alert">{pairing.error}</p>{/if}
          <div class="row">
            <button
              class="button danger"
              type="button"
              disabled={pairing.busy}
              onclick={() => pair(true)}
            >
              {pairing.busy ? 'Joining…' : 'Replace and join'}
            </button>
            <button class="button" type="button" onclick={() => (losing = null)}>Cancel</button>
          </div>
        </Modal>
      {/if}
    {/if}
    <div class="row between">
      <h2>Other devices</h2>
      {#if paired.length > 0 && own.online}
        <button class="button primary" disabled={syncing.busy} onclick={() => sync()}>
          {syncing.busy ? 'Syncing…' : 'Sync network'}
        </button>
      {/if}
    </div>
    {#if syncing.error}<p class="notice error" role="alert">{syncing.error}</p>{/if}
    {#if network}
      <p class="muted" role="status">
        Synced with {plural(network.peers_synced, 'device')}{network.peers_unreachable > 0
          ? `, ${network.peers_unreachable} not reachable`
          : ''}: {network.cells_received} changes received, {network.cells_sent} sent.
      </p>
    {/if}
    {#each outcomes as { device, stats, error } (device.id)}
      <p class={['notice', error ? 'error' : 'success']} role="status">
        {#if stats}
          Synced with {device.name}: {stats.cells_received} changes received, {stats.cells_sent} sent.
        {:else}
          {device.name}: {error}
        {/if}
      </p>
    {/each}
    <ul class="list">
      {#each paired as device (device.id)}
        <li>
          <div class="grow">
            <strong>{device.name}</strong>
            <span class="muted small">seen {moment(device.last_seen_ms)}</span>
            <p class="mono muted">{device.endpoint_id}</p>
          </div>
          {#if own.online}
            <button
              class="button small"
              disabled={syncing.busy}
              aria-label="Sync with {device.name}"
              onclick={() => sync(device.endpoint_id)}
            >
              Sync
            </button>
          {/if}
          <Confirm
            label="Unpair"
            title="Unpair {device.name}?"
            action={async () => {
              await client.unpairDevice(device.endpoint_id)
              await devices.reload()
            }}
          >
            It keeps its library, but does not sync with your devices anymore.
          </Confirm>
        </li>
      {:else}
        <li class="muted">No other devices yet.</li>
      {/each}
    </ul>
  {/snippet}
</Loading>
