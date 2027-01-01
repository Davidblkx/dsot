import { render, screen, waitFor } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test, vi } from 'vitest'

import App from '../src/App.svelte'
import ReportIssueModal from '../src/components/ReportIssueModal.svelte'
import type { DsotClient } from '../src/lib/client'
import { AuthStore } from '../src/lib/stores/auth.svelte'
import { router } from '../src/lib/stores/router.svelte'
import { config, fakeClient, health, show } from './fakes'

const button = (name: string) => screen.findByRole('button', { name })
const status = (changes = {}) => ({
  configured: true,
  repo: 'me/music',
  log_file_available: true,
  ...changes,
})
const created = { number: 42, html_url: 'https://github.com/me/music/issues/42' }

function open(client: DsotClient) {
  const onclose = vi.fn()
  show(client, ReportIssueModal, { onclose })
  return { onclose, user: userEvent.setup() }
}

test('without a token, the way to the settings is shown', async () => {
  const client = fakeClient({
    health: health(),
    listArtists: [],
    githubStatus: status({ configured: false }),
    getConfig: {
      config: config(),
      warnings: [],
      synced_keys: [],
      env_overridden_keys: [],
      config_path: null,
    },
  })
  render(App, { client, auth: new AuthStore(client) })
  const user = userEvent.setup()
  await user.click(await button('Report'))
  expect(await screen.findByText('Issues: Read and write')).toBeVisible()
  expect(screen.queryByLabelText('Title')).toBeNull()
  await user.click(await button('Open GitHub settings'))
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(router.path).toBe('/settings')
  expect(await screen.findByLabelText('Repository')).toHaveValue('Davidblkx/dsot')
  expect(screen.getByLabelText('GitHub token')).toHaveValue('')
  // The other tabs still work.
  await user.click(screen.getByRole('tab', { name: 'General' }))
  expect(screen.getByLabelText('Device name')).toBeVisible()
  await user.click(await button('Report'))
  await user.click(await button('Open GitHub settings'))
  expect(await screen.findByLabelText('Repository')).toBeVisible()
})

test('an issue is created with its context', async () => {
  router.go('/inbox')
  const client = fakeClient({ githubStatus: status(), createGitHubIssue: created })
  const { onclose, user } = open(client)
  const title = await screen.findByLabelText('Title')
  expect(title).toHaveFocus()
  expect(await button('Create issue')).toBeDisabled()
  await user.type(title, 'It broke')
  await user.click(screen.getByLabelText('Bug'))
  await user.type(screen.getByLabelText('Description'), 'When I click')
  await user.click(screen.getByLabelText(/Attach recent logs/))
  await user.click(await button('Create issue'))
  const link = await screen.findByRole('link', { name: 'Open it on GitHub' })
  expect(link).toHaveAttribute('href', created.html_url)
  expect(link).toHaveAttribute('target', '_blank')
  expect(link).toHaveAttribute('rel', 'noopener noreferrer')
  expect(screen.getByRole('status')).toHaveTextContent('Issue #42 was created')
  expect(client.createGitHubIssue).toHaveBeenCalledExactlyOnceWith({
    title: 'It broke',
    description: 'When I click',
    kind: 'bug',
    context: {
      platform: 'web',
      screen: '/inbox',
      viewport: `${window.innerWidth}x${window.innerHeight}`,
      client_info: navigator.userAgent,
    },
    attach_logs: true,
  })
  await user.click(await button('Report another'))
  expect(await screen.findByLabelText('Title')).toHaveValue('')
  expect(screen.getByLabelText('None')).toBeChecked()
  expect(screen.getByLabelText(/Attach recent logs/)).not.toBeChecked()
  await user.click(await button('Cancel'))
  expect(onclose).toHaveBeenCalledOnce()
})

test('problems are shown and the text is kept', async () => {
  const createGitHubIssue = () => {
    throw new Error('GitHub: the token is wrong or has expired')
  }
  const githubStatus = status({ log_file_available: false })
  const { user } = open(fakeClient({ githubStatus, createGitHubIssue }))
  await user.type(await screen.findByLabelText('Title'), 'It broke')
  expect(screen.queryByLabelText(/Attach recent logs/)).toBeNull()
  await user.click(await button('Create issue'))
  expect(await screen.findByRole('alert')).toHaveTextContent('the token is wrong')
  expect(screen.getByLabelText('Title')).toHaveValue('It broke')
  expect(await button('Create issue')).toBeEnabled()
})

test('a report is not lost by accident', async () => {
  const { onclose, user } = open(fakeClient({ githubStatus: status() }))
  await user.type(await screen.findByLabelText('Description'), 'Something')
  const cancel = () => screen.getByRole('dialog').dispatchEvent(new Event('cancel'))
  cancel() // what Escape does
  await user.click(await button('Keep writing'))
  expect(screen.getByLabelText('Description')).toHaveValue('Something')
  await user.click(await button('Close'))
  expect(onclose).not.toHaveBeenCalled()
  await user.click(await button('Discard'))
  expect(onclose).toHaveBeenCalledOnce()
})

test('labels are separated by commas', async () => {
  router.go('/settings?tab=GitHub')
  const view = {
    config: config(),
    warnings: [],
    synced_keys: [],
    env_overridden_keys: [],
    config_path: null,
  }
  const client = fakeClient({
    health: health(),
    getConfig: view,
    patchConfig: { ...view, restart_required: false },
  })
  render(App, { client, auth: new AuthStore(client) })
  const user = userEvent.setup()
  await user.type(await screen.findByLabelText(/Labels of every issue/), 'from app, web ,')
  await user.click(await button('Save'))
  const github = { default_labels: ['from app', 'web'] }
  await waitFor(() => expect(client.patchConfig).toHaveBeenCalledWith({ github }))
})
