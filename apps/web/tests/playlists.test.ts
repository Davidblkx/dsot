import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'

import { notice } from '../src/lib/stores/notice.svelte'
import { player } from '../src/lib/stores/player.svelte'
import { router } from '../src/lib/stores/router.svelte'
import PlaylistDetailView from '../src/routes/PlaylistDetailView.svelte'
import PlaylistsView from '../src/routes/PlaylistsView.svelte'
import ReleaseView from '../src/routes/ReleaseView.svelte'
import SearchView from '../src/routes/SearchView.svelte'
import { FakeAudio } from './audio'
import { fakeClient, listItem, playlist, queue, release, releaseDetails, show } from './fakes'

const [a, b] = [listItem('a', 'A'), listItem('b', 'B')]
const mix = playlist('p1', 'Mix', [a, b], { description: 'for the car' })
const summary = { ...mix, track_count: 2, total_duration_ms: 120_000 }
const press = async (name: string | RegExp) =>
  userEvent.click(await screen.findByRole('button', { name }))

let disconnect = () => {}
beforeEach(() => vi.stubGlobal('Audio', FakeAudio))
afterEach(() => {
  disconnect()
  vi.unstubAllGlobals()
})

test('playlists are listed, created, played, copied and deleted', async () => {
  const client = fakeClient({
    listPlaylists: [summary],
    createPlaylist: playlist('p2', 'New'),
    duplicatePlaylist: playlist('p3', 'Mix (copy)'),
    deletePlaylist: undefined,
    startQueue: queue('q', [a, b]),
    setActiveQueueItem: queue('q', [a, b]),
    getQueue: queue('q', [a, b]),
  })
  disconnect = player.connect(client)
  show(client, PlaylistsView)
  const list = await screen.findByRole('list', { name: 'Playlists' })
  expect(list).toHaveTextContent('Mix 2 tracks · 2:00')
  expect(within(list).getByRole('link')).toHaveAttribute('href', '/playlists/p1')
  await press('Play Mix')
  expect(client.startQueue).toHaveBeenCalledWith({ playlist_id: 'p1' })
  await waitFor(() => expect(player.snapshot.track?.title).toBe('A'))
  await press('Duplicate Mix')
  expect(client.duplicatePlaylist).toHaveBeenCalledWith('p1')
  expect(client.listPlaylists).toHaveBeenCalledTimes(2)
  await press('Delete')
  const dialog = screen.getByRole('dialog', { name: 'Delete Mix?' })
  await userEvent.click(within(dialog).getByRole('button', { name: 'Delete' }))
  expect(client.deletePlaylist).toHaveBeenCalledWith('p1')

  await press('New playlist')
  await userEvent.type(screen.getByLabelText('Name'), 'New')
  await press('Save')
  expect(client.createPlaylist).toHaveBeenCalledWith({ name: 'New', description: undefined })
  await waitFor(() => expect(router.path).toBe('/playlists/p2'))
})

test('a playlist is edited and played from any track', async () => {
  const client = fakeClient({
    getPlaylist: mix,
    updatePlaylist: mix,
    reorderPlaylistItem: { ...mix, items: [b, a] },
    removePlaylistItem: { ...mix, items: [b] },
    duplicatePlaylist: playlist('p3', 'Mix (copy)'),
    startQueue: queue('q', [b, a]),
    setActiveQueueItem: queue('q', [b, a]),
    getQueue: queue('q', [b, a]),
  })
  disconnect = player.connect(client)
  show(client, PlaylistDetailView, { id: 'p1' })
  expect(await screen.findByText('for the car')).toBeVisible()
  await press('Edit')
  await userEvent.clear(screen.getByLabelText('Description'))
  await press('Save')
  expect(client.updatePlaylist).toHaveBeenCalledWith('p1', { name: 'Mix', description: '' })
  await press('Move B up')
  expect(client.reorderPlaylistItem).toHaveBeenCalledWith('p1', 'b', 0)
  await waitFor(() => expect(screen.getByRole('button', { name: 'Move B up' })).toBeDisabled())
  await press('Play A')
  expect(client.startQueue).toHaveBeenCalledWith({ playlist_id: 'p1', start_index: 1 })
  await press('Remove A')
  expect(client.removePlaylistItem).toHaveBeenCalledWith('p1', 'a')
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Play A' })).toBeNull())
  // The queue that was started stays as it is.
  expect(player.queue?.items).toHaveLength(2)
  await press('Duplicate')
  await waitFor(() => expect(router.path).toBe('/playlists/p3'))
})

test('an album is played, and added to playlists', async () => {
  const track = (id: string, title: string) => ({
    id,
    mbid: null,
    release_id: 'r1',
    recording_id: `c-${id}`,
    disc_number: 1,
    position: 1,
    title,
    duration_ms: null,
    artist: null,
    playable_asset_id: `f-${id}`,
  })
  const client = fakeClient({
    getRelease: releaseDetails(release('r1', 'Trust'), {
      tracks: [track('a', 'A'), track('b', 'B')],
    }),
    listPlaylists: [summary],
    addToPlaylist: mix,
    createPlaylist: playlist('p2', 'Fresh'),
    startQueue: queue('q', [a, b]),
    setActiveQueueItem: queue('q', [a, b]),
    getQueue: queue('q', [a, b]),
  })
  disconnect = player.connect(client)
  show(client, ReleaseView, { id: 'r1' })
  await press('Play album')
  expect(client.startQueue).toHaveBeenCalledWith({ release_id: 'r1' })
  await press('More for Trust')
  await press('Add to playlist…')
  await screen.findByRole('option', { name: 'Mix' })
  await userEvent.selectOptions(screen.getByLabelText('Playlist'), 'p1')
  await press('Add')
  expect(client.addToPlaylist).toHaveBeenCalledWith('p1', ['c-a', 'c-b'])
  await waitFor(() => expect(notice.text).toBe('Added to the playlist “Mix”.'))
  await press('More for B')
  await press('Add to playlist…')
  await userEvent.type(await screen.findByLabelText('Name'), 'Fresh')
  await press('Add')
  expect(client.createPlaylist).toHaveBeenCalledWith({ name: 'Fresh', recording_ids: ['c-b'] })
})

test('playlists are found', async () => {
  const none = { artists: [], composers: [], release_groups: [], releases: [], recordings: [] }
  const found = { ...none, tracks: [], inbox_items: [], playable_recordings: [], playlists: [mix] }
  router.go('/search?q=mix')
  show(fakeClient({ search: found }), SearchView)
  const link = await screen.findByRole('link', { name: 'Mix for the car' })
  expect(link).toHaveAttribute('href', '/playlists/p1')
})
