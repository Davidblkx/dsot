import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import CatalogView from '../src/routes/CatalogView.svelte'
import InboxView from '../src/routes/InboxView.svelte'
import { router } from '../src/lib/stores/router.svelte'
import { fakeClient, inboxEntry, release, show } from './fakes'

const button = (name: string) => screen.findByRole('button', { name })

test('releases are found in catalogs and imported', async () => {
  const client = fakeClient({
    catalogProviders: [
      { name: 'deezer', enabled: true, available: true, reason: null },
      { name: 'discogs', enabled: true, available: false, reason: 'no token' },
    ],
    catalogSearch: {
      results: [
        {
          provider: 'deezer',
          external_id: '302127',
          title: 'Trust',
          artist: 'Low',
          release_date: '2002',
          track_count: 13,
        },
      ],
      problems: [{ provider: 'musicbrainz', message: 'timed out' }],
    },
    catalogImport: { release: release('r1', 'Trust') },
  })
  show(client, CatalogView)
  const user = userEvent.setup()
  await user.type(await screen.findByLabelText('Release'), 'trust')
  expect(screen.getByText(/Discogs is not used: no token/)).toBeVisible()
  expect(screen.getByRole('option', { name: 'Discogs' })).toBeDisabled()
  await user.click(await button('Search'))
  expect(await screen.findByText('2002 · 13 tracks')).toBeVisible()
  expect(screen.getByText(/MusicBrainz did not answer: timed out/)).toBeVisible()
  expect(client.catalogSearch).toHaveBeenCalledWith({ q: 'trust' })
  await user.click(await button('Import Trust from Deezer'))
  const link = await screen.findByRole('link', { name: 'Show in library' })
  expect(link).toHaveAttribute('href', '/releases/r1')
  expect(client.catalogImport).toHaveBeenCalledWith('deezer:302127')
})

const album = {
  title: '13 files not imported: Trust',
  source_dir: '/in/trust',
  is_here: true,
  suggestions: ['deezer:302127'],
}

test('entries are listed by status, added and moved on', async () => {
  const client = fakeClient({
    listInbox: (status?: string) => (status === 'failed' ? [] : [inboxEntry()]),
    createInboxItem: inboxEntry(),
    failInboxItem: inboxEntry(),
    deleteInboxItem: undefined,
  })
  show(client, InboxView)
  const user = userEvent.setup()
  await user.type(screen.getByLabelText('New entry'), 'Look up Low')
  await user.click(await button('Add'))
  await waitFor(() => expect(client.createInboxItem).toHaveBeenCalledWith('note', 'Look up Low'))
  await user.click(await button('Mark as failed'))
  expect(client.failInboxItem).toHaveBeenCalledWith('i1')
  await user.click(await button('Delete'))
  const dialog = await screen.findByRole('dialog')
  await user.click(within(dialog).getByRole('button', { name: 'Delete' }))
  await waitFor(() => expect(client.deleteInboxItem).toHaveBeenCalledWith('i1'))
  await user.click(screen.getByRole('tab', { name: 'Failed' }))
  expect(await screen.findByText('Nothing here.')).toBeVisible()
  expect(router.query('status')).toBe('failed')
  await user.click(screen.getByRole('tab', { name: 'All' }))
  await waitFor(() => expect(client.listInbox).toHaveBeenLastCalledWith(undefined))
})

test('a suggestion imports the files if they are here', async () => {
  const report = { imported: [], errors: [], inbox: [] }
  const client = fakeClient({ listInbox: [inboxEntry({ album })], importDirectory: report })
  show(client, InboxView)
  await userEvent.click(await button('Import deezer:302127 and resolve'))
  const request = { path: '/in/trust', release_id: 'deezer:302127' }
  await waitFor(() => expect(client.importDirectory).toHaveBeenCalledWith(request))
})

test('otherwise it imports the release and resolves the entry', async () => {
  const client = fakeClient({
    listInbox: [inboxEntry({ album: { ...album, is_here: false } })],
    catalogImport: { release: release('r1', 'Trust') },
    resolveInboxItem: inboxEntry(),
  })
  show(client, InboxView)
  await userEvent.click(await button('Import deezer:302127 and resolve'))
  await waitFor(() => expect(client.resolveInboxItem).toHaveBeenCalledWith('i1', 'r1'))
})

test('entries are resolved by hand, and reopened', async () => {
  let status: 'pending' | 'resolved' = 'pending'
  const found = {
    artists: [],
    release_groups: [],
    composers: [],
    releases: [release('r1', 'Trust')],
    recordings: [],
  }
  const client = fakeClient({
    listInbox: () => [inboxEntry({ status })],
    search: found,
    resolveInboxItem: () => void (status = 'resolved'),
    reopenInboxItem: () => void (status = 'pending'),
  })
  show(client, InboxView)
  const user = userEvent.setup()
  await user.click(await button('Resolve…'))
  await user.click(await button('Resolve'))
  expect(await screen.findByRole('alert')).toHaveTextContent('Search for an entry')
  await user.type(screen.getByLabelText('Search'), 'trust{Tab}')
  await screen.findByRole('option', { name: 'Album release: Trust' })
  await user.click(await button('Resolve'))
  await user.click(await button('Reopen'))
  expect(client.resolveInboxItem).toHaveBeenCalledWith('i1', 'r1')
  expect(await button('Resolve…')).toBeVisible()
})
