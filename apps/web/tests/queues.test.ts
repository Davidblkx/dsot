import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'

import PlayerBar from '../src/components/PlayerBar.svelte'
import TrackList from '../src/components/TrackList.svelte'
import { ApiClientError, type ListItem, type LoopMode, type QueueDetails } from '../src/lib/client'
import { notice } from '../src/lib/stores/notice.svelte'
import { player } from '../src/lib/stores/player.svelte'
import QueuesView from '../src/routes/QueuesView.svelte'
import { FakeAudio } from './audio'
import { fakeClient, listItem, playlist, queue, releaseDetails, release, show } from './fakes'

const [a, b, c] = [listItem('a', 'A'), listItem('b', 'B'), listItem('c', 'C')]
const settle = () => vi.waitFor(() => Promise.resolve())
let disconnect = () => {}
beforeEach(() => vi.stubGlobal('Audio', FakeAudio))
afterEach(() => {
  disconnect()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

/** A server with this queue, which answers like the real one. */
function serve(start: QueueDetails, more: Record<string, unknown> = {}) {
  let now = start
  const set = (changes: Partial<QueueDetails>) => (now = { ...now, ...changes })
  const step = (by: number) => (_: string, step: { from: string; ended: boolean }) => {
    const index = now.items.findIndex(({ id }) => id === step.from)
    const repeats = now.loop_mode === 'track' && step.ended
    let next = repeats ? index : index + by
    if (now.loop_mode !== 'off') next = (next + now.items.length) % now.items.length
    const item = now.items[next] ?? null
    if (item) set({ active_item_id: item.id })
    return item
  }
  const client = fakeClient({
    startQueue: () => now,
    activeQueue: () => now,
    getQueue: () => now,
    resumeQueue: () => now,
    nextQueueItem: step(1),
    previousQueueItem: step(-1),
    setActiveQueueItem: (_: string, active_item_id: string) => set({ active_item_id }),
    setQueueLoop: (_: string, loop_mode: LoopMode) => set({ loop_mode }),
    listQueues: [],
    ...more,
  })
  disconnect = player.connect(client)
  return { client, set }
}

const plays = (title: string) =>
  waitFor(() => expect(player.snapshot).toMatchObject({ track: { title } }))

test('a queue goes on by itself until its end', async () => {
  const { client } = serve(queue('q', [a, b]))
  await player.start({ release_id: 'r1' }, 'Trust')
  expect(FakeAudio.last.src).toBe('/stream/f-a')
  FakeAudio.last.tell('playing')
  FakeAudio.last.tell('ended')
  await plays('B')
  expect(FakeAudio.last.src).toBe('/stream/f-b')
  expect(client.nextQueueItem).toHaveBeenLastCalledWith('q', { from: 'a', ended: true })
  expect(player.currentItem).toBe('b')
  FakeAudio.last.tell('playing')
  FakeAudio.last.tell('ended')
  await settle()
  expect(player.snapshot).toMatchObject({ status: 'stopped', track: { title: 'B' } })
  await player.togglePlayPause()
  expect(player.snapshot).toMatchObject({ status: 'fetching', queue_item_id: 'b' })
})

test('the queue or a track is repeated', async () => {
  serve(queue('q', [a, b]))
  await player.start({ release_id: 'r1' })
  show(fakeClient(), PlayerBar)
  const user = userEvent.setup()
  await user.click(screen.getByRole('button', { name: 'Loop: off' }))
  await user.click(await screen.findByRole('button', { name: 'Loop: the queue' }))
  await screen.findByRole('button', { name: 'Loop: this track' })
  FakeAudio.last.tell('ended')
  await settle()
  expect(player.snapshot.track?.title).toBe('A')
  await waitFor(() => expect(FakeAudio.last.play).toHaveBeenCalledTimes(2))
  await user.click(screen.getByRole('button', { name: 'Next' }))
  await plays('B')
  await player.toggleLoop()
  await player.toggleLoop()
  expect(player.queue?.loop_mode).toBe('queue')
  FakeAudio.last.tell('ended')
  await plays('A')
})

test('the buttons of the player skip tracks', async () => {
  const { client } = serve(queue('q', [a, b, c]))
  await player.start({ release_id: 'r1' })
  show(fakeClient(), PlayerBar)
  const user = userEvent.setup()
  expect(screen.getByRole('link', { name: 'Queue' })).toHaveAttribute('href', '/queues')
  await user.click(screen.getByRole('button', { name: 'Next' }))
  await plays('B')
  await user.click(screen.getByRole('button', { name: 'Previous' }))
  await plays('A')
  // Quick ones add up.
  await Promise.all([player.next(), player.next()])
  await plays('C')
  expect(client.nextQueueItem).toHaveBeenLastCalledWith('q', { from: 'b', ended: false })
  await player.next()
  expect(player.snapshot.status).toBe('idle')
})

test('tracks that cannot be played are skipped, but not forever', async () => {
  const { client } = serve(queue('q', [a, b], { loop_mode: 'queue' }))
  await player.start({ release_id: 'r1' })
  FakeAudio.last.tell('error')
  await settle()
  expect(player.snapshot).toMatchObject({ status: 'error', track: { title: 'A' } })
  expect(client.nextQueueItem).not.toHaveBeenCalled()
  FakeAudio.last.tell('ended')
  await plays('B')
  for (let calls = 1; calls <= 5; calls += 1) {
    await waitFor(() => expect(player.snapshot.status).toBe('fetching'))
    expect(client.nextQueueItem).toHaveBeenCalledTimes(calls)
    FakeAudio.last.tell('error')
  }
  await settle()
  expect(player.snapshot.status).toBe('error')
  expect(client.nextQueueItem).toHaveBeenCalledTimes(5)
})

test('changes of other devices are shown while it plays', async () => {
  vi.useFakeTimers()
  const { client, set } = serve(queue('q', [a]))
  await player.start({ release_id: 'r1' })
  FakeAudio.last.tell('playing')
  set({ items: [a, b] })
  await vi.advanceTimersByTimeAsync(5000)
  expect(player.queue?.items).toHaveLength(2)
  client.getQueue.mockRejectedValue(new ApiClientError(404, 'not_found', 'gone'))
  await vi.advanceTimersByTimeAsync(5000)
  expect(player.queue).toBeNull()
  expect(player.snapshot.status).toBe('playing')
  await player.stop()
  const asked = client.getQueue.mock.calls.length
  await vi.advanceTimersByTimeAsync(20_000)
  expect(client.getQueue).toHaveBeenCalledTimes(asked)
})

test('the desktop app goes through the queue by itself', async () => {
  vi.useFakeTimers()
  const playing = (item: ListItem, status = 'playing', continues = true) => ({
    status,
    track: { asset_id: item.playable_asset_id, recording_id: item.recording_id, title: item.title },
    position_ms: 0,
    queue_id: 'q',
    queue_item_id: item.id,
    continues,
  })
  let state = playing(a)
  const client = fakeClient(
    {
      startQueue: queue('q', [a, b]),
      getQueue: () => queue('q', [a, b], { active_item_id: state.queue_item_id }),
      playbackPlayQueueItem: () => state,
      playbackState: () => state,
      playbackNext: () => (state = playing(b)),
      playbackPrevious: () => (state = playing(a)),
      playbackStop: () => state,
      playbackSetVolume: () => state,
      playbackSetMuted: () => state,
    },
    { mode: 'desktop' },
  )
  disconnect = player.connect(client)
  await player.start({ release_id: 'r1' })
  expect(client.playbackPlayQueueItem).toHaveBeenCalledWith('q', 'a')
  state = playing(a, 'stopped')
  await vi.advanceTimersByTimeAsync(250)
  state = playing(b)
  await vi.advanceTimersByTimeAsync(250)
  expect(player.snapshot).toMatchObject({ status: 'playing', track: { title: 'B' } })
  expect(player.queue?.active_item_id).toBe('b')
  await player.previous()
  expect(player.snapshot.track?.title).toBe('A')
  await player.next()
  expect(player.snapshot.track?.title).toBe('B')
  state = playing(b, 'stopped', false)
  await vi.advanceTimersByTimeAsync(500)
  const asked = client.playbackState.mock.calls.length
  await vi.advanceTimersByTimeAsync(2000)
  expect(client.playbackState).toHaveBeenCalledTimes(asked)
  expect(client.nextQueueItem).not.toHaveBeenCalled()
})

test('tracks are added to the queue', async () => {
  const track = {
    id: 't1',
    mbid: null,
    release_id: 'r1',
    recording_id: 'c-b',
    disc_number: 1,
    position: 1,
    title: 'B',
    duration_ms: null,
    artist: null,
    playable_asset_id: null,
  }
  const { client } = serve(queue('q', [a]), { enqueue: queue('q', [a, b]) })
  show(client, TrackList, { release: releaseDetails(release('r1', 'Trust'), { tracks: [track] }) })
  const user = userEvent.setup()
  await user.click(screen.getByRole('button', { name: 'More for B' }))
  await user.click(screen.getByRole('button', { name: 'Play next' }))
  expect(client.enqueue).toHaveBeenCalledWith(['c-b'], true)
  await waitFor(() => expect(notice.text).toBe('“B” plays next.'))
  expect(player.queue?.items).toHaveLength(2)
  await user.click(screen.getByRole('button', { name: 'More for B' }))
  await user.click(screen.getByRole('button', { name: 'Add to queue' }))
  expect(client.enqueue).toHaveBeenLastCalledWith(['c-b'], false)
})

test('the queue is edited', async () => {
  const { client, set } = serve(queue('q', [a, b, c]), {
    shuffleQueue: () => set({ items: [a, c, b] }),
    reorderQueueItem: () => set({ items: [c, a, b] }),
    removeQueueItem: () => set({ items: [c, a] }),
    listPlaylists: [playlist('p1', 'Mix')],
    syncQueueToPlaylist: () => set({ items: [a], source_playlist_id: 'p1' }),
    saveQueueAsPlaylist: playlist('p2', 'Evening'),
  })
  show(client, QueuesView)
  const user = userEvent.setup()
  const press = async (name: string) => user.click(await screen.findByRole('button', { name }))
  const list = await screen.findByRole('list', { name: 'Tracks in the queue' })
  const titles = () =>
    within(list)
      .getAllByRole('button', { name: /^Play/ })
      .map((button) => button.getAttribute('aria-label')?.replace('Play ', ''))
  expect(titles()).toEqual(['A', 'B', 'C'])
  expect(within(list).getAllByRole('listitem')[0]).toHaveAttribute('aria-current', 'true')
  expect(screen.getByText(/Started on nas · 3 tracks · 3:00/)).toBeVisible()
  await press('Shuffle')
  await waitFor(() => expect(titles()).toEqual(['A', 'C', 'B']))
  await press('Move C up')
  expect(client.reorderQueueItem).toHaveBeenCalledWith('q', 'c', 0)
  await press('Remove B')
  expect(client.removeQueueItem).toHaveBeenCalledWith('q', 'b')
  await waitFor(() => expect(titles()).toEqual(['C', 'A']))

  await press('Save as playlist')
  const name = screen.getByLabelText('Name')
  await user.clear(name)
  await user.type(name, 'Evening')
  await press('Save')
  expect(client.saveQueueAsPlaylist).toHaveBeenCalledWith('q', 'Evening')
  await press('Sync to playlist')
  await screen.findByRole('option', { name: 'Mix' })
  await user.selectOptions(screen.getByLabelText('Playlist'), 'p1')
  await press('Sync')
  expect(client.syncQueueToPlaylist).toHaveBeenCalledWith('q', 'p1')
  await waitFor(() => expect(titles()).toEqual(['A']))
  await press('Play A')
  expect(player.snapshot).toMatchObject({ status: 'fetching', queue_item_id: 'a' })
})

test('the queue is there as soon as a page is opened with it', async () => {
  const client = fakeClient({ activeQueue: queue('q', [a, b]), listQueues: [] })
  show(client, QueuesView)
  disconnect = player.connect(client)
  expect(await screen.findByRole('list', { name: 'Tracks in the queue' })).toBeVisible()
})

test('a queue of another device is resumed or deleted', async () => {
  const summary = {
    ...queue('q2', [], { name: 'Dinner', device_name: 'phone', is_active_here: false }),
    track_count: 12,
    total_duration_ms: 2_400_000,
    active_track_title: 'B',
  }
  const resumed = queue('q2', [a, b], { name: 'Dinner', active_item_id: 'b' })
  const client = fakeClient({
    listQueues: [summary],
    resumeQueue: resumed,
    setActiveQueueItem: resumed,
    getQueue: resumed,
    deleteQueue: undefined,
  })
  disconnect = player.connect(client)
  show(client, QueuesView)
  const user = userEvent.setup()
  expect(await screen.findByText(/Nothing is in the queue/)).toBeVisible()
  const list = await screen.findByRole('list', { name: 'Saved queues' })
  expect(list).toHaveTextContent(/Dinner In use phone · .* · 12 tracks · 40:00 · at “B”/)
  await user.click(within(list).getByRole('button', { name: 'Delete' }))
  const dialog = screen.getByRole('dialog', { name: 'Delete Dinner?' })
  await user.click(within(dialog).getByRole('button', { name: 'Delete' }))
  expect(client.deleteQueue).toHaveBeenCalledWith('q2')
  await user.click(screen.getByRole('button', { name: 'Resume Dinner' }))
  expect(client.resumeQueue).toHaveBeenCalledWith('q2')
  await plays('B')
  expect(await screen.findByRole('list', { name: 'Tracks in the queue' })).toBeVisible()
  await waitFor(() => expect(screen.getByText('There are no other queues.')).toBeVisible())
})
