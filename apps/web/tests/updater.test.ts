import { render, screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { beforeEach, expect, test } from 'vitest'

import App from '../src/App.svelte'
import type { UpdateInfo } from '../src/lib/client'
import { AuthStore } from '../src/lib/stores/auth.svelte'
import { router } from '../src/lib/stores/router.svelte'
import { updater, UpdaterStore } from '../src/lib/stores/updater.svelte'
import { config, fakeClient, health } from './fakes'

const info = (changes: Partial<UpdateInfo> = {}): UpdateInfo => ({
  available: true,
  current_version: '0.2.0',
  version: '0.3.0',
  notes: 'Faster <b>search</b>',
  pub_date: '2026-12-30T15:00:00Z',
  can_install_in_place: true,
  release_url: 'https://github.com/Davidblkx/dsot/releases/tag/v0.3.0',
  ...changes,
})
const newest = info({
  available: false,
  version: null,
  notes: null,
  pub_date: null,
  release_url: null,
})
const offline = () => {
  throw new Error('no answer from GitHub')
}

function start(answers: Record<string, unknown>, supportsUpdates = true) {
  const client = fakeClient(
    {
      health: health({ core_version: '0.2.0', auth_required: false }),
      listArtists: [],
      getConfig: {
        config: config(),
        warnings: [],
        synced_keys: [],
        env_overridden_keys: [],
        config_path: null,
      },
      ...answers,
    },
    supportsUpdates ? { mode: 'desktop', supportsAuth: false, supportsUpdates } : {},
  )
  render(App, { client, auth: new AuthStore(client) })
  return { client, user: userEvent.setup() }
}
const banner = () => screen.findByRole('region', { name: 'Update' })
const noBanner = () => expect(screen.queryByRole('region', { name: 'Update' })).toBeNull()

// What a start of the app does.
beforeEach(() => Object.assign(updater, fresh()))
const fresh = () => ({
  autoCheck: true,
  dismissedVersion: null,
  update: null,
  checking: false,
  installing: false,
  error: null,
})

test('the web interface knows nothing about updates', async () => {
  router.go('/settings?tab=Updates')
  const { client } = start({ checkForUpdate: info() }, false)
  expect(await screen.findByLabelText('Device name')).toBeVisible()
  expect(screen.queryByRole('tab', { name: 'Updates' })).toBeNull()
  expect(client.checkForUpdate).not.toHaveBeenCalled()
  noBanner()
})

test('a new version is announced and installed', async () => {
  let finish = () => {}
  const installUpdate = () => new Promise<void>((resolve) => (finish = resolve))
  const { client, user } = start({ checkForUpdate: info(), installUpdate })
  const shown = within(await banner())
  expect(shown.getByRole('status')).toHaveTextContent('DSOT v0.3.0 is available')
  expect(client.checkForUpdate).toHaveBeenCalledOnce()
  await user.click(shown.getByRole('button', { name: 'Update & Restart' }))
  expect(shown.getByRole('button', { name: 'Installing…' })).toBeDisabled()
  expect(shown.getByRole('button', { name: 'Dismiss' })).toBeDisabled()
  finish()
  // Until the app restarts, it cannot be done twice.
  await waitFor(() => expect(client.installUpdate).toHaveBeenCalledOnce())
  expect(shown.getByRole('button', { name: 'Installing…' })).toBeDisabled()
})

test('a failed installation says why and can be tried again', async () => {
  const installUpdate = () => {
    throw new Error('its signature is not valid')
  }
  const { user } = start({ checkForUpdate: info(), installUpdate })
  const shown = within(await banner())
  await user.click(shown.getByRole('button', { name: 'Update & Restart' }))
  expect(await shown.findByRole('alert')).toHaveTextContent('its signature is not valid')
  expect(shown.getByRole('button', { name: 'Update & Restart' })).toBeEnabled()
})

test('packages are downloaded from GitHub', async () => {
  const { client, user } = start({ checkForUpdate: info({ can_install_in_place: false }) })
  const shown = within(await banner())
  expect(shown.queryByRole('button', { name: 'Update & Restart' })).toBeNull()
  const link = shown.getByRole('link', { name: 'Download from GitHub' })
  expect(link).toHaveAttribute('href', info().release_url)
  expect(link).toHaveAttribute('target', '_blank')
  expect(link).toHaveAttribute('rel', 'noopener noreferrer')
  await user.click(shown.getByRole('link', { name: 'What is new' }))
  expect(await screen.findByText(/Installed via package manager/)).toBeVisible()
  expect(client.installUpdate).not.toHaveBeenCalled()
})

test('a dismissed version stays away, but not the next one', async () => {
  const { user } = start({ checkForUpdate: info() })
  await user.click(within(await banner()).getByRole('button', { name: 'Dismiss' }))
  noBanner()
  const next = new UpdaterStore()
  const client = (version: string) =>
    fakeClient({ checkForUpdate: info({ version }) }, { supportsUpdates: true })
  await next.checkOnStartup(client('0.3.0'))
  expect(next.announced).toBe(false)
  await next.checkOnStartup(client('0.4.0'))
  expect(next.announced).toBe(true)
})

test('without a connection, starting is quiet and checking is not', async () => {
  router.go('/settings?tab=Updates')
  const { client, user } = start({ checkForUpdate: offline })
  expect(await screen.findByText('This is DSOT v0.2.0.')).toBeVisible()
  expect(client.checkForUpdate).toHaveBeenCalledOnce()
  expect(screen.queryByRole('alert')).toBeNull()
  expect(screen.queryByText('Up to date')).toBeNull()
  await user.click(screen.getByRole('button', { name: 'Check for updates' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('no answer from GitHub')
  expect(screen.getByRole('button', { name: 'Check for updates' })).toBeEnabled()
})

test('the check at the start can be turned off', async () => {
  router.go('/settings?tab=Updates')
  const { user } = start({ checkForUpdate: newest })
  const check = await screen.findByLabelText(/Check for updates when DSOT starts/)
  expect(check).toBeChecked()
  await user.click(check)
  const next = new UpdaterStore()
  expect(next.autoCheck).toBe(false)
  const client = fakeClient({ checkForUpdate: info() }, { supportsUpdates: true })
  await next.checkOnStartup(client)
  expect(client.checkForUpdate).not.toHaveBeenCalled()
  // The button still works.
  await user.click(screen.getByRole('button', { name: 'Check for updates' }))
  expect(await screen.findByText('Up to date')).toBeVisible()
})

test('the settings show what is new as plain text', async () => {
  router.go('/settings?tab=Updates')
  start({ checkForUpdate: info() })
  const shown = within(await screen.findByRole('region', { name: 'New version' }))
  expect(shown.getByRole('heading')).toHaveTextContent('v0.3.0 is available')
  expect(shown.getByText('Faster <b>search</b>')).toBeVisible()
  expect(shown.getByRole('button', { name: 'Update & Restart' })).toBeEnabled()
})
