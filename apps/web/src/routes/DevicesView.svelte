<script lang="ts">
  import Confirm from '../components/Confirm.svelte'
  import Copy from '../components/Copy.svelte'
  import Loading from '../components/Loading.svelte'
  import type { SyncOutcome } from '../lib/client'
  import { useClient } from '../lib/context'
  import { moment } from '../lib/format'
  import { Action, Loader } from '../lib/loader.svelte'

  const client = useClient()
  const devices = new Loader(() => client.listDevices())
  const inviting = new Action()
  const pairing = new Action()
  const syncing = new Action()
  let invitation = $state<string | null>(null)
  let ticket = $state('')
  let outcomes = $state.raw<SyncOutcome[]>([])

  const invite = () =>
    inviting.run(async () => {
      invitation = await client.createInvite()
    })

  async function pair(event: SubmitEvent) {
    event.preventDefault()
    await pairing.run(async () => {
      const report = await client.pairDevice(ticket.trim())
      outcomes = [report.sync]
      ticket = ''
      await devices.reload()
    })
  }

  const sync = (target?: string) =>
    syncing.run(async () => {
      outcomes = await client.syncNow(target)
      await devices.reload()
    })
</script>

<h1>Devices</h1>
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
        <form class="card" onsubmit={pair}>
          <h2>Pair with a ticket</h2>
          <label class="field">
            <span>Ticket of the other device</span>
            <textarea class="mono" rows="3" bind:value={ticket} required></textarea>
          </label>
          <button class="button" disabled={pairing.busy}>
            {pairing.busy ? 'Pairing…' : 'Pair'}
          </button>
          {#if pairing.error}<p class="notice error" role="alert">{pairing.error}</p>{/if}
        </form>
      </div>
    {/if}
    <div class="row between">
      <h2>Paired devices</h2>
      {#if paired.length > 0 && own.online}
        <button class="button primary" disabled={syncing.busy} onclick={() => sync()}>
          {syncing.busy ? 'Syncing…' : 'Sync all'}
        </button>
      {/if}
    </div>
    {#if syncing.error}<p class="notice error" role="alert">{syncing.error}</p>{/if}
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
