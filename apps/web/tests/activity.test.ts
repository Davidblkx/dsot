import { render, screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import App from '../src/App.svelte'
import type { TaskInfo } from '../src/lib/client'
import { AuthStore } from '../src/lib/stores/auth.svelte'
import { router } from '../src/lib/stores/router.svelte'
import { artist, discography, fakeClient, health, task } from './fakes'

function start(answers: Record<string, unknown>) {
  const client = fakeClient({ health: health(), listArtists: [], ...answers })
  render(App, { client, auth: new AuthStore(client) })
  return client
}

test('running tasks are counted, shown and cancelled', async () => {
  const mirror = task({
    id: 7,
    kind: 'mirror',
    title: 'Mirror to nas',
    completed: 3,
    total: 12,
    bytes_transferred: 1536,
    detail: 'nas — offline: phone',
  })
  const scanning = task({ id: 8 })
  let tasks: TaskInfo[] = [scanning, mirror]
  const client = start({
    listTasks: () => tasks,
    cancelTask: () => {
      tasks = [scanning, { ...mirror, cancellable: false }]
      return true
    },
  })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Activity, 2 running' }))
  const card = within(screen.getByRole('article', { name: 'Mirror to nas' }))
  const bar = card.getByRole('progressbar')
  expect(bar).toHaveAttribute('max', '12')
  expect(bar).toHaveAttribute('value', '3')
  expect(card.getByText(/^3 \/ 12 files · 1.5 KiB · 0:0/)).toBeVisible()
  expect(card.getByText('nas — offline: phone')).toBeVisible()
  const scan = within(screen.getByRole('article', { name: 'Scan all storages' }))
  expect(scan.getByRole('progressbar')).not.toHaveAttribute('value')

  await user.click(card.getByRole('button', { name: 'Cancel' }))
  expect(client.cancelTask).toHaveBeenCalledWith(7)
  expect(await card.findByRole('button', { name: 'Stopping…' })).toBeDisabled()
})

test('finished tasks are explained and cleared', async () => {
  const finished = { finished_at_ms: Date.now(), cancellable: false }
  let tasks = [
    task({ ...finished, id: 3, status: 'failed', title: 'Sync with nas', error: 'timed out' }),
    task({ ...finished, id: 2, status: 'cancelled' }),
    task({ ...finished, id: 1, status: 'completed', title: 'Import downloads' }),
  ]
  const client = start({
    listTasks: () => tasks,
    clearFinishedTasks: () => {
      tasks = []
      return 3
    },
  })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Activity' }))
  const recent = within(await screen.findByRole('region', { name: 'Recent' }))
  expect(recent.getByText('timed out')).toBeVisible()
  const badges = ['failed', 'cancelled', 'completed']
  for (const badge of badges) expect(recent.getByText(badge)).toBeVisible()
  await user.click(recent.getByRole('button', { name: 'Clear finished' }))
  expect(await screen.findByText(/Nothing happened since/)).toBeVisible()
  expect(client.clearFinishedTasks).toHaveBeenCalled()
})

test('only the library uses the whole width', async () => {
  const low = {
    ...artist('a1', 'Low'),
    aliases: [],
    release_groups: [],
    discography: discography(),
  }
  start({ getArtist: low, duplicateArtistGroups: [] })
  expect(await screen.findByRole('main')).toHaveClass('wide')
  router.go('/artists/a1')
  expect(await screen.findByRole('heading', { name: 'Low' })).toBeVisible()
  expect(screen.getByRole('main')).not.toHaveClass('wide')
  router.go('/artists/aggregate')
  expect(await screen.findByRole('heading', { name: 'Suggested duplicates' })).toBeVisible()
  await waitFor(() => expect(screen.queryByRole('heading', { name: 'Low' })).toBeNull())
})
