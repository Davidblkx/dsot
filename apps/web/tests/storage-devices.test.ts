import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import {
  ApiClientError,
  type DeviceList,
  type NetworkSyncReport,
  type SyncOutcome,
} from '../src/lib/client'
import DevicesView from '../src/routes/DevicesView.svelte'
import StorageView from '../src/routes/StorageView.svelte'
import { fakeClient, mirrorStatus, show, storage } from './fakes'

const button = (name: string) => screen.findByRole('button', { name })
const cacheStats = { files: 1, bytes: 10, pinned_files: 0, pinned_bytes: 0, max_bytes: 100 }
const catalogProviders = [{ name: 'deezer', enabled: true, available: true, reason: null }]
const importReport = {
  target_volume: 'default',
  dry_run: false,
  imported: [
    {
      source_dir: '/in/trust',
      title: 'Trust',
      artist: 'Low',
      release_id: 'r1',
      files: [{ status: 'copied' }, { status: 'already_present' }],
      errors: [{ path: 'a.flac', error: 'damaged' }],
    },
  ],
  inbox: [{ source_dir: '/in/x', album: 'Unknown', track_count: 2, reason: 'no match' }],
  errors: [],
}

test('storages show their state', async () => {
  const usb = storage({
    name: 'usb',
    mode: 'read_only',
    no_metadata: true,
    priority: 5,
    health: { status: 'unavailable', reason: 'not mounted' },
  })
  show(fakeClient({ storageStatus: [storage(), usb], cacheStats }), StorageView)
  const card = within(await screen.findByRole('listitem', { name: 'usb' }))
  for (const text of ['unavailable', 'not mounted', 'read-only', 'priority 5', 'tags protected']) {
    expect(card.getByText(text)).toBeVisible()
  }
  expect(card.queryByRole('button', { name: /Organize/ })).toBeNull()
  const other = within(screen.getByRole('listitem', { name: 'default' }))
  for (const text of ['available', 'managed', '3 files'])
    expect(other.getByText(text)).toBeVisible()
  expect(other.queryByText('tags protected')).toBeNull()
})

test('mirroring is watched and started', async () => {
  let status = mirrorStatus({
    enabled_volumes: ['default'],
    pending: 2,
    failed_peers: ['laptop'],
    errors: [{ item: 'cloud', reason: 'no credentials' }],
  })
  let finish = () => {}
  const client = fakeClient({
    storageStatus: [storage({ auto_mirror: true, mirror_pending: 2 })],
    cacheStats,
    mirrorStatus: () => status,
    mirrorNow: () =>
      new Promise((resolve) => {
        status = { ...status, active: true, current_volume: 'default' }
        finish = () => {
          status = mirrorStatus({ enabled_volumes: ['default'], completed: 1, pending: 1 })
          resolve({ completed: 1, skipped: 1, stopped: false })
        }
      }),
  })
  show(client, StorageView)
  const panel = within(await screen.findByRole('region', { name: 'Mirroring' }))
  expect(await panel.findByText('idle')).toBeVisible()
  expect(panel.getByText(/0 files copied .* 2 pending/)).toBeVisible()
  expect(panel.getByText('Not reachable: laptop')).toBeVisible()
  expect(panel.getByText('cloud: no credentials')).toBeVisible()
  const card = within(screen.getByRole('listitem', { name: 'default' }))
  expect(card.getByText('auto-mirror')).toBeVisible()
  expect(card.getByText('3 files, 2 still to mirror')).toBeVisible()

  await userEvent.click(panel.getByRole('button', { name: 'Mirror now' }))
  expect(await panel.findByText('active')).toBeVisible()
  expect(panel.getByRole('button', { name: 'Mirroring…' })).toBeDisabled()
  finish()
  expect(await panel.findByText(/1 file copied, 1 not available right now/)).toBeVisible()
  expect(await panel.findByText('idle')).toBeVisible()
  expect(panel.getByRole('button', { name: 'Mirror now' })).toBeEnabled()
  await waitFor(() => expect(client.storageStatus).toHaveBeenCalledTimes(2))
})

test('without a mirror there is nothing to start', async () => {
  show(fakeClient({ storageStatus: [storage()], cacheStats }), StorageView)
  expect(await screen.findByText(/No storage gets a copy of every file/)).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Mirror now' })).toBeNull()
  expect(screen.queryByText('auto-mirror')).toBeNull()
})

test('files are only renamed after a preview', async () => {
  const planned = [{ asset_id: 'x', from: 'a.flac', to: 'Low/Trust/1-01 - a.flac' }]
  const client = fakeClient({
    storageStatus: [storage()],
    cacheStats,
    storageOrganize: ({ dry_run }: { dry_run: boolean }) => ({
      planned,
      unchanged: 2,
      errors: [],
      moved: dry_run ? 0 : 1,
      tags: null,
    }),
  })
  show(client, StorageView)
  const user = userEvent.setup()
  await user.click(await button('Organize default'))
  expect(await screen.findByText('→ Low/Trust/1-01 - a.flac')).toBeVisible()
  expect(client.storageOrganize.mock.calls).toEqual([[{ volume: 'default', dry_run: true }]])
  await user.click(await button('Apply changes'))
  expect(await screen.findByText(/Moved 1 file\./)).toBeVisible()
  const request = { volume: 'default', dry_run: false, write_tags: false }
  expect(client.storageOrganize).toHaveBeenLastCalledWith(request)
})

test('a folder is typed in the browser and imported', async () => {
  const client = fakeClient({
    storageStatus: [storage()],
    cacheStats,
    catalogProviders,
    importDirectory: importReport,
  })
  show(client, StorageView)
  const user = userEvent.setup()
  await user.click(await button('Import folder'))
  expect(screen.queryByRole('button', { name: 'Choose folder…' })).toBeNull()
  await user.type(screen.getByLabelText('Folder'), '/in')
  await user.type(await screen.findByLabelText('Release'), 'deezer:1')
  await user.click(await button('Import'))
  expect(await screen.findByRole('link', { name: 'Trust' })).toHaveAttribute('href', '/releases/r1')
  expect(screen.getByText('2 files, 1 skipped as already there')).toBeVisible()
  expect(screen.getByText('a.flac: damaged')).toBeVisible()
  expect(screen.getByRole('link', { name: 'Waiting in the inbox' })).toBeVisible()
  expect(client.importDirectory).toHaveBeenCalledWith({
    path: '/in',
    volume: 'default',
    release_id: 'deezer:1',
    write_tags: false,
    as_is: false,
    dry_run: false,
  })
  expect(client.storageStatus).toHaveBeenCalledTimes(2)
})

test('the desktop app asks for a folder', async () => {
  const picked = ['/home/me/in', null]
  const client = fakeClient(
    { storageStatus: [storage()], cacheStats, catalogProviders, pickFolder: () => picked.shift() },
    { canPickNativeFolder: true },
  )
  show(client, StorageView)
  const user = userEvent.setup()
  await user.click(await button('Import folder'))
  await user.click(await button('Choose folder…'))
  await waitFor(() => expect(screen.getByLabelText('Folder')).toHaveValue('/home/me/in'))
  await user.click(await button('Choose folder…')) // and cancel
  expect(screen.getByLabelText('Folder')).toHaveValue('/home/me/in')
})

test('scans and the space for downloads', async () => {
  const client = fakeClient({
    storageStatus: [storage()],
    cacheStats,
    cachePrune: { evicted: 1, freed_bytes: 10, remaining_bytes: 0, errors: [] },
    storageScan: {
      volumes_scanned: ['default'],
      volumes_skipped: [{ volume: 'usb', reason: 'not mounted' }],
      scanned: 5,
      added: 2,
      updated: 0,
      pruned: 0,
      inbox_queued: 1,
      errors: [],
    },
  })
  show(client, StorageView)
  const user = userEvent.setup()
  await user.click(await button('Scan default'))
  expect(await screen.findByText(/Scanned 5 files in default/)).toBeVisible()
  expect(client.storageScan).toHaveBeenCalledWith({ volumes: ['default'] })
  expect(screen.getByText('usb was skipped: not mounted')).toBeVisible()
  await user.click(await button('Free space'))
  expect(await screen.findByText('Removed 1 file, 10 B.')).toBeVisible()
})

const phone = { id: 'p', endpoint_id: 'abc', name: 'phone', last_seen_ms: null }
const devices = (online: boolean): DeviceList => ({
  this: { name: 'nas', endpoint_id: 'def', library_id: 'l', online, addresses: ['10.0.0.1:1'] },
  paired: [phone],
})
const outcome = (changes: Partial<SyncOutcome> = {}): SyncOutcome => ({
  device: phone,
  stats: { cells_sent: 4, cells_received: 7, rounds: 1 },
  error: null,
  ...changes,
})

const network = (outcomes: SyncOutcome[]): NetworkSyncReport => ({
  peers_synced: outcomes.filter(({ stats }) => stats).length,
  peers_unreachable: outcomes.filter(({ error }) => error).length,
  cells_sent: 0,
  cells_received: 0,
  outcomes,
})

test('a library is only replaced after a confirmation', async () => {
  const details = {
    artists: 2,
    release_groups: 0,
    releases: 0,
    recordings: 1,
    inbox_items: 0,
    paired_devices: 1,
  }
  const client = fakeClient({
    listDevices: devices(true),
    pairDevice: (_: string, replace: boolean) => {
      if (!replace) throw new ApiClientError(409, 'library_not_empty', 'has a library', details)
      return { device: phone, sync: outcome() }
    },
  })
  show(client, DevicesView)
  const user = userEvent.setup()
  const ticket = await screen.findByLabelText('Ticket of the other device')
  await user.type(ticket, 'dsot1xyz')
  await user.click(await button('Join network'))
  const title = 'Replace the library on this device?'
  let dialog = within(await screen.findByRole('dialog', { name: title }))
  for (const text of ['2 artists', '1 recording', '1 paired device']) {
    expect(dialog.getByText(text)).toBeVisible()
  }
  expect(dialog.queryByText('0 releases')).toBeNull()
  expect(dialog.getByText('Your audio files on disk will not be deleted.')).toBeVisible()
  await user.click(dialog.getByRole('button', { name: 'Cancel' }))
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(ticket).toHaveValue('dsot1xyz')

  await user.click(await button('Join network'))
  dialog = within(await screen.findByRole('dialog', { name: title }))
  await user.click(dialog.getByRole('button', { name: 'Replace and join' }))
  expect(await screen.findByText(/7 changes received, 4 sent/)).toBeVisible()
  expect(client.pairDevice.mock.calls).toEqual([
    ['dsot1xyz', false],
    ['dsot1xyz', false],
    ['dsot1xyz', true],
  ])
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(ticket).toHaveValue('')
})

test('devices are invited, paired, synced and removed', async () => {
  const failed = outcome({ stats: null, error: 'not reachable' })
  const client = fakeClient({
    listDevices: devices(true),
    createInvite: 'dsot1abc',
    pairDevice: { device: phone, sync: outcome() },
    syncNow: network([failed]),
    unpairDevice: undefined,
  })
  show(client, DevicesView)
  const user = userEvent.setup()
  await user.click(await button('Create pairing ticket'))
  expect(await screen.findByLabelText('Pairing ticket')).toHaveValue('dsot1abc')
  await user.click(await button('Copy'))
  expect(await button('Copied')).toBeVisible()
  expect(await navigator.clipboard.readText()).toBe('dsot1abc')

  await user.type(screen.getByLabelText('Ticket of the other device'), ' dsot1xyz ')
  await user.click(await button('Join network'))
  expect(await screen.findByText(/7 changes received, 4 sent/)).toBeVisible()
  expect(client.pairDevice).toHaveBeenCalledWith('dsot1xyz', false)
  await user.click(await button('Sync network'))
  expect(await screen.findByText(/Synced with 0 devices, 1 not reachable/)).toBeVisible()
  expect(await screen.findByText('phone: not reachable')).toBeVisible()
  await user.click(await button('Sync with phone'))
  expect(client.syncNow.mock.calls).toEqual([[undefined], ['abc']])
  await user.click(await button('Unpair'))
  const dialog = await screen.findByRole('dialog', { name: 'Unpair phone?' })
  await user.click(within(dialog).getByRole('button', { name: 'Unpair' }))
  await waitFor(() => expect(client.unpairDevice).toHaveBeenCalledWith('abc'))
})

test('without networking, nothing is offered that cannot work', async () => {
  show(fakeClient({ listDevices: devices(false) }), DevicesView)
  expect(await screen.findByText('offline')).toBeVisible()
  expect(screen.getByText('phone')).toBeVisible()
  for (const name of ['Create pairing ticket', 'Join network', 'Sync network']) {
    expect(screen.queryByRole('button', { name })).toBeNull()
  }
})
