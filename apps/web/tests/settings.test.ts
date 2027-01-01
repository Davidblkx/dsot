import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test, vi } from 'vitest'

import type { ConfigPatch, ConfigView } from '../src/lib/client'
import SettingsView from '../src/routes/SettingsView.svelte'
import { config, fakeClient, show } from './fakes'

const button = (name: string) => screen.findByRole('button', { name })
const open = async (name: string) => userEvent.click(await screen.findByRole('tab', { name }))
const view = (changes: Partial<ConfigView> = {}): ConfigView => ({
  config: config(),
  warnings: [],
  synced_keys: [],
  env_overridden_keys: [],
  config_path: '/etc/dsot.toml',
  ...changes,
})

test('settings are saved, with a hint to restart', async () => {
  const client = fakeClient({
    getConfig: view({
      warnings: [
        { kind: 'invalid_value', key: 'log.level', reason: 'expected a level' },
        { kind: 'unknown_key', key: 'log.levle' },
      ],
    }),
    patchConfig: (patch: ConfigPatch) => {
      const after = config()
      after.device.name = String(patch.device?.['name'])
      return { ...view({ config: after }), restart_required: true }
    },
  })
  show(client, SettingsView)
  const user = userEvent.setup()
  const name = await screen.findByLabelText('Device name')
  expect(screen.getByRole('alert')).toHaveTextContent(/log.level.*expected a level.*unknown/)
  expect(await button('Save')).toBeDisabled()
  await user.clear(name)
  await user.type(name, 'attic')
  await user.clear(screen.getByLabelText('Log file'))
  await user.click(await button('Save'))
  expect(await screen.findByText(/Restart DSOT/)).toBeVisible()
  const patch = { device: { name: 'attic' }, log: { file: null } }
  expect(client.patchConfig).toHaveBeenCalledWith(patch)
  expect(screen.queryByText('Some settings are ignored')).toBeNull()
  expect(await button('Save')).toBeDisabled()
})

test('changes are kept if they are refused, and can be discarded', async () => {
  const refuse = () => {
    throw new Error('device.name: must not be empty')
  }
  show(fakeClient({ getConfig: view(), patchConfig: refuse }), SettingsView)
  const user = userEvent.setup()
  await user.type(await screen.findByLabelText('Device name'), '!')
  await user.click(await button('Save'))
  expect(await screen.findByRole('alert')).toHaveTextContent('must not be empty')
  expect(screen.getByLabelText('Device name')).toHaveValue('nas!')
  await user.click(await button('Discard changes'))
  expect(screen.getByLabelText('Device name')).toHaveValue('nas')
})

test('secrets are only sent if they are typed', async () => {
  const patchConfig = { ...view(), restart_required: false }
  const client = fakeClient({ getConfig: view(), patchConfig })
  show(client, SettingsView)
  const user = userEvent.setup()
  await open('Catalogs')
  const token = screen.getByLabelText('Discogs token')
  expect(token).toHaveValue('')
  expect(token).toHaveAttribute('placeholder', '••••••••')
  await user.type(token, 'x')
  await user.clear(token)
  expect(await button('Save')).toBeDisabled()
  await user.click(await button('Move MusicBrainz up'))
  await user.click(await button('Save'))
  const providers = ['musicbrainz', 'deezer', 'discogs']
  await waitFor(() => expect(client.patchConfig).toHaveBeenCalledWith({ catalog: { providers } }))
  await user.type(screen.getByLabelText('Discogs token'), 'secret')
  await user.click(await button('Save'))
  const discogs = { token: 'secret' }
  await waitFor(() => expect(client.patchConfig).toHaveBeenLastCalledWith({ catalog: { discogs } }))
  await user.click(await button('Remove Discogs token'))
  await user.click(await button('Save'))
  await waitFor(() =>
    expect(client.patchConfig).toHaveBeenLastCalledWith({ catalog: { discogs: { token: null } } }),
  )
})

test('storages are added, changed and removed', async () => {
  const client = fakeClient(
    {
      getConfig: view(),
      patchConfig: { ...view(), restart_required: false },
      pickFolder: '/mnt/usb',
    },
    { canPickNativeFolder: true },
  )
  show(client, SettingsView)
  const user = userEvent.setup()
  await open('Storage')
  await user.type(await screen.findByLabelText('Name'), 'default')
  expect(await button('Add folder')).toBeDisabled() // there is one
  await user.clear(screen.getByLabelText('Name'))
  await user.type(screen.getByLabelText('Name'), 'usb')
  await user.click(await button('Add folder'))
  const usb = within(await screen.findByRole('region', { name: 'usb' }))
  await user.click(usb.getByRole('button', { name: 'Choose folder…' }))
  await waitFor(() => expect(usb.getByLabelText('Folder')).toHaveValue('/mnt/usb'))
  await user.click(await button('Remove cloud'))
  await user.click(await button('Save'))
  await waitFor(() => expect(client.patchConfig).toHaveBeenCalled())
  const [patch] = client.patchConfig.mock.calls[0] as [ConfigPatch]
  expect(patch).toEqual({
    storage: {
      local: { usb: expect.objectContaining({ path: '/mnt/usb', mode: 'read_only' }) },
      remove_s3: ['cloud'],
    },
  })
})

test('automatic syncs are set in minutes and seconds', async () => {
  const client = fakeClient({
    getConfig: view(),
    patchConfig: { ...view(), restart_required: false },
  })
  show(client, SettingsView)
  const user = userEvent.setup()
  await open('Network')
  const interval = await screen.findByLabelText(/^Sync every so many minutes/)
  expect(interval).toHaveValue(15)
  await user.click(screen.getByLabelText('Sync when DSOT starts'))
  await user.clear(interval)
  await user.type(interval, '30')
  const debounce = screen.getByLabelText(/^Sync after changes/)
  await user.clear(debounce)
  await user.type(debounce, '0')
  await user.click(await button('Save'))
  await waitFor(() =>
    expect(client.patchConfig).toHaveBeenCalledWith({
      network: {
        auto_sync_on_start: false,
        auto_sync_interval_secs: 1800,
        auto_sync_debounce_secs: 0,
      },
    }),
  )
})

test('dangling files are deleted after a look and a confirmation', async () => {
  const file = { volume: 'default', relative_path: 'old/a.mp3' }
  const reports = [
    { files: [{ ...file, size_bytes: 2048 }], total_bytes: 2048, volumes_skipped: [] },
    {
      files: [],
      total_bytes: 0,
      volumes_skipped: [{ volume: 'usb', reason: 'not mounted' }],
    },
  ]
  const client = fakeClient({
    getConfig: view(),
    findDanglingFiles: () => reports.shift(),
    deleteDanglingFiles: { deleted_count: 1, freed_bytes: 2048, skipped: [] },
  })
  show(client, SettingsView)
  const user = userEvent.setup()
  await open('Storage')
  await user.click(await button('Check for dangling files'))
  expect(await screen.findByText('default/old/a.mp3')).toBeVisible()
  expect(screen.getByText('1 file, 2.0 KiB in total')).toBeVisible()
  await user.click(await button('Delete dangling files'))
  expect(client.deleteDanglingFiles).not.toHaveBeenCalled()
  const dialog = await screen.findByRole('dialog', { name: 'Delete 1 file?' })
  await user.click(within(dialog).getByRole('button', { name: 'Delete for good' }))
  expect(await screen.findByText('Deleted 1 file, 2.0 KiB freed.')).toBeVisible()
  expect(client.deleteDanglingFiles).toHaveBeenCalledWith([file])

  await user.click(await button('Check for dangling files'))
  expect(await screen.findByText('No dangling files found.')).toBeVisible()
  expect(screen.getByText('usb was skipped: not mounted')).toBeVisible()
})

test('a new token is shown once', async () => {
  const token = { id: 't', name: 'backup', created_at_ms: 0, last_used_ms: null }
  const client = fakeClient({
    getConfig: view(),
    listTokens: [token],
    createToken: { ...token, token: 'dsot_tok_1' },
    revokeToken: undefined,
  })
  show(client, SettingsView)
  const user = userEvent.setup()
  await open('Server')
  await user.type(await screen.findByLabelText('Name of the token'), 'backup')
  await user.click(await button('Create token'))
  expect(await screen.findByLabelText('Token')).toHaveValue('dsot_tok_1')
  await user.click(await button('Close'))
  expect(screen.queryByDisplayValue('dsot_tok_1')).toBeNull()
  await user.click(await button('Revoke'))
  const dialog = await screen.findByRole('dialog', { name: 'Revoke backup?' })
  await user.click(within(dialog).getByRole('button', { name: 'Revoke' }))
  await waitFor(() => expect(client.revokeToken).toHaveBeenCalledWith('t'))
})

test('the desktop app has no tokens, but opens other servers', async () => {
  const client = fakeClient(
    { getConfig: view(), openRemoteServer: undefined },
    { mode: 'desktop', supportsAuth: false, canOpenRemoteServer: true },
  )
  show(client, SettingsView)
  const user = userEvent.setup()
  await open('Server')
  expect(screen.queryByRole('region', { name: 'API tokens' })).toBeNull()
  await user.type(await screen.findByLabelText('Address of the server'), 'http://nas:8080')
  await user.click(await button('Open'))
  await waitFor(() => expect(client.openRemoteServer).toHaveBeenCalledWith('http://nas:8080'))
})

test('the theme is remembered', async () => {
  show(fakeClient({ getConfig: view() }), SettingsView)
  await open('Appearance')
  await userEvent.click(screen.getByLabelText('Light'))
  expect(localStorage.getItem('dsot.theme')).toBe('light')
})

test('mirroring needs a managed storage', async () => {
  const client = fakeClient({
    getConfig: view(),
    patchConfig: { ...view(), restart_required: false },
  })
  show(client, SettingsView)
  await open('Storage')
  const user = userEvent.setup()
  const label = /Mirror the whole library here/
  const cloud = within(await screen.findByRole('region', { name: 'cloud' }))
  expect(cloud.getByLabelText(label)).toBeDisabled()
  await user.selectOptions(cloud.getByLabelText('Mode'), 'managed')
  await user.click(cloud.getByLabelText(label))
  const folder = within(screen.getByRole('region', { name: 'default' }))
  await user.click(folder.getByLabelText(label))
  await user.selectOptions(folder.getByLabelText('Mode'), 'read_only')
  expect(folder.getByLabelText(label)).not.toBeChecked()

  const speed = screen.getByLabelText(/Speed limit for mirroring/)
  await user.clear(speed)
  await user.type(speed, '2.5')
  const parallel = screen.getByLabelText('Files to mirror at the same time')
  await user.clear(parallel)
  await user.type(parallel, '3')
  await user.click(await button('Save'))
  await waitFor(() =>
    expect(client.patchConfig).toHaveBeenCalledWith({
      storage: {
        mirror_max_concurrent: 3,
        mirror_max_bytes_per_sec: 2_500_000,
        local: { default: { mode: 'read_only' } },
        s3: { cloud: { mode: 'managed', auto_mirror: true } },
      },
    }),
  )
})

test('the limits for queues are edited in minutes', async () => {
  const change = { ...view(), restart_required: false }
  const client = fakeClient({ getConfig: view(), patchConfig: change })
  show(client, SettingsView)
  const user = userEvent.setup()
  await open('Playback')
  const length = screen.getByLabelText(/shorter than, in minutes/)
  expect(length).toHaveValue(30)
  await user.clear(length)
  await user.type(length, '10')
  const tracks = screen.getByLabelText(/at most so many tracks/)
  await user.clear(tracks)
  await user.type(tracks, '0')
  await user.click(await button('Save'))
  const playback = { queue_prune_min_duration_secs: 600, queue_prune_min_tracks: 0 }
  expect(client.patchConfig).toHaveBeenCalledWith({ playback })
  expect(await screen.findByText('Saved.')).toBeVisible()
  expect(screen.queryByText(/Restart DSOT/)).toBeNull()
})

test('shared settings say so', async () => {
  const env_overridden_keys = ['musicbrainz.contact', 'github.repo']
  const change = { ...view(), restart_required: false }
  const client = fakeClient({ getConfig: view({ env_overridden_keys }), patchConfig: change })
  show(client, SettingsView)
  for (const name of ['General', 'Network', 'Storage', 'Server']) {
    await open(name)
    expect(screen.queryByText('Synced across devices')).toBeNull()
    expect(screen.getByText('/etc/dsot.toml')).toBeVisible()
  }
  for (const [name, overridden] of [
    ['Playback', null],
    ['Catalogs', 'musicbrainz.contact'],
    ['GitHub', 'github.repo'],
  ] as const) {
    await open(name)
    expect(screen.getByText('Synced across devices')).toBeVisible()
    expect(screen.queryByText('/etc/dsot.toml')).toBeNull()
    const note = screen.queryByText(/because an environment variable sets it/)
    if (overridden) expect(note).toHaveTextContent(`value of ${overridden},`)
    else expect(note).toBeNull()
  }
  const user = userEvent.setup()
  await user.type(screen.getByLabelText('GitHub token'), 'secret')
  await user.click(await button('Save'))
  expect(client.patchConfig).toHaveBeenCalledWith({ github: { token: 'secret' } })
  expect(await screen.findByText('Saved.')).toBeVisible()
})

test('changes of other devices show up, but never replace what is typed', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  try {
    const now = config()
    const client = fakeClient({ getConfig: () => view({ config: structuredClone(now) }) })
    show(client, SettingsView)
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
    await user.click(await screen.findByRole('tab', { name: 'Playback' }))
    const most = screen.getByLabelText(/Most queues to keep/)
    now.playback.queue_max_saved = 7
    await vi.advanceTimersByTimeAsync(5000)
    expect(most).toHaveValue(7)
    await user.clear(most)
    await user.type(most, '12')
    now.playback.queue_max_saved = 8
    await vi.advanceTimersByTimeAsync(10_000)
    expect(most).toHaveValue(12)
  } finally {
    vi.useRealTimers()
  }
})
