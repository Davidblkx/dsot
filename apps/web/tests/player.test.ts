import { fireEvent, render, screen, waitFor } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'

import PlayerBar from '../src/components/PlayerBar.svelte'
import TrackList from '../src/components/TrackList.svelte'
import type { PlaybackSnapshot, PlaybackTrack } from '../src/lib/client'
import { player } from '../src/lib/stores/player.svelte'
import RecordingView from '../src/routes/RecordingView.svelte'
import SearchView from '../src/routes/SearchView.svelte'
import { router } from '../src/lib/stores/router.svelte'
import { artist, fakeClient, release, show } from './fakes'

const canada: PlaybackTrack = {
  asset_id: 'f1',
  recording_id: 'c1',
  title: 'Canada',
  artist: 'Low',
  release_id: 'r1',
  release_title: 'Trust',
  duration_ms: 223_000,
}
const recording = {
  id: 'c1',
  mbid: null,
  title: 'Canada',
  duration_ms: 223_000,
  isrc: null,
  artist_id: 'a1',
}

/** jsdom has audio elements that do nothing. */
class FakeAudio extends EventTarget {
  static last: FakeAudio
  src = ''
  volume = 1
  muted = false
  currentTime = 0
  duration = NaN
  ended = false
  failure: Error | null = null
  play = vi.fn(async () => {
    if (this.failure) throw this.failure
  })
  pause = vi.fn(() => this.tell('pause'))
  load = vi.fn()

  constructor() {
    super()
    FakeAudio.last = this
  }

  hasAttribute = () => this.src !== ''
  removeAttribute = () => (this.src = '')
  tell(event: string, changes: Partial<FakeAudio> = {}) {
    Object.assign(this, changes)
    this.dispatchEvent(new Event(event))
  }
}

let disconnect = () => {}
beforeEach(() => vi.stubGlobal('Audio', FakeAudio))
afterEach(() => {
  disconnect()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

function connect(answers: Record<string, unknown> = {}, mode: 'web' | 'desktop' = 'web') {
  const client = fakeClient(answers, { mode })
  disconnect = player.connect(client)
  return client
}

test('the browser plays, pauses, seeks and stops', async () => {
  connect()
  await player.playAsset(canada)
  const audio = FakeAudio.last
  expect(audio.src).toBe('/stream/f1')
  expect(player.snapshot).toMatchObject({ status: 'fetching', duration_ms: 223_000 })
  audio.tell('durationchange', { duration: 222.5 })
  audio.tell('playing')
  audio.tell('timeupdate', { currentTime: 1.5 })
  expect(player.snapshot).toMatchObject({
    status: 'playing',
    position_ms: 1500,
    duration_ms: 222_500,
  })
  await player.togglePlayPause()
  expect(player.snapshot.status).toBe('paused')
  await player.togglePlayPause()
  expect(audio.play).toHaveBeenCalledTimes(2)
  audio.tell('playing')
  await player.seek(60_000)
  expect(audio.currentTime).toBe(60)
  expect(player.snapshot.position_ms).toBe(60_000)

  audio.tell('ended', { ended: true })
  expect(player.snapshot).toMatchObject({ status: 'stopped', position_ms: 0, track: canada })
  await player.togglePlayPause()
  expect(player.snapshot.status).toBe('fetching')
  await player.stop()
  expect(player.snapshot).toMatchObject({ status: 'idle', track: null })
  expect(audio.src).toBe('')
  audio.tell('error')
  expect(player.snapshot.error).toBeNull()
})

test('volume and muting are remembered', async () => {
  connect()
  await player.setVolume(0.25)
  await player.toggleMute()
  await player.playAsset(canada)
  expect(FakeAudio.last).toMatchObject({ volume: 0.25, muted: true })
  await player.setVolume(7)
  expect(FakeAudio.last.volume).toBe(1)
  await player.setVolume(0.5)
  disconnect()
  connect()
  expect(player.snapshot).toMatchObject({ volume: 0.5, muted: true })
  await player.toggleMute()
  expect(localStorage.getItem('dsot.player.muted')).toBe('false')
})

test('problems of the browser are explained', async () => {
  const client = connect({ getRecording: { ...recording, releases: [], playable_asset_id: null } })
  await player.playAsset(canada)
  FakeAudio.last.tell('error')
  expect(player.snapshot.status).toBe('error')
  expect(player.snapshot.error).toMatch(/cannot be played/)
  FakeAudio.last.failure = new DOMException('', 'NotAllowedError')
  await player.togglePlayPause()
  expect(player.snapshot.error).toMatch(/Press play again/)
  FakeAudio.last.failure = new DOMException('', 'AbortError')
  await player.togglePlayPause()
  expect(player.snapshot).toMatchObject({ status: 'fetching', error: null })

  await player.playRecording('c1', 'Canada')
  expect(client.getRecording).toHaveBeenCalledWith('c1')
  expect(player.snapshot).toMatchObject({ status: 'error', error: 'It has no audio file.' })
})

function desktop(changes: Partial<PlaybackSnapshot> = {}): PlaybackSnapshot {
  return {
    status: 'playing',
    track: canada,
    position_ms: 0,
    duration_ms: 223_000,
    volume: 1,
    muted: false,
    error: null,
    ...changes,
  }
}

test('the desktop app plays and is asked how far it is', async () => {
  vi.useFakeTimers()
  let state = desktop({ status: 'fetching' })
  let started = (_: PlaybackSnapshot) => {}
  const client = connect(
    {
      playbackPlay: () => new Promise((resolve) => (started = resolve)),
      playbackState: () => state,
      playbackPause: () => (state = desktop({ status: 'paused', position_ms: 900 })),
      playbackResume: () => (state = desktop({ position_ms: 900 })),
      playbackSeek: (position_ms: number) => (state = desktop({ position_ms })),
      playbackStop: () => (state = desktop({ status: 'stopped' })),
      playbackSetVolume: () => state,
      playbackSetMuted: () => state,
    },
    'desktop',
  )
  expect(player.snapshot.status).toBe('idle')
  const playing = player.playAsset(canada)
  expect(player.snapshot.status).toBe('fetching')
  // It still tells about the last track.
  state = desktop({ status: 'stopped' })
  await vi.advanceTimersByTimeAsync(250)
  expect(player.snapshot.status).toBe('fetching')
  state = desktop({ position_ms: 500 })
  started(state)
  await playing
  expect(client.playbackPlay).toHaveBeenCalledWith('f1')
  expect(player.snapshot).toMatchObject({ status: 'playing', position_ms: 500 })
  state = desktop({ position_ms: 750 })
  await vi.advanceTimersByTimeAsync(250)
  expect(player.snapshot.position_ms).toBe(750)

  await player.togglePlayPause()
  expect(player.snapshot.status).toBe('paused')
  const asked = client.playbackState.mock.calls.length
  await vi.advanceTimersByTimeAsync(2000)
  expect(client.playbackState).toHaveBeenCalledTimes(asked)
  await player.togglePlayPause()
  await player.seek(60_000.4)
  expect(client.playbackSeek).toHaveBeenCalledWith(60_000)
  await player.setVolume(0.5)
  await player.toggleMute()
  expect(client.playbackSetVolume).toHaveBeenLastCalledWith(0.5)
  expect(client.playbackSetMuted).toHaveBeenLastCalledWith(true)
  expect(player.snapshot).toMatchObject({ volume: 0.5, muted: true, position_ms: 60_000 })
  await player.stop()
  await vi.advanceTimersByTimeAsync(1000)
  expect(player.snapshot.status).toBe('idle')
})

test('problems of the desktop app are shown', async () => {
  const failed = desktop({ status: 'error', error: 'no audio device can be used' })
  connect({ playbackPlayRecording: failed, playbackState: failed }, 'desktop')
  await player.playRecording('c1', 'Canada')
  expect(player.snapshot).toMatchObject({ status: 'error', error: failed.error })
})

test('the bar shows and controls the track', async () => {
  connect()
  await player.playAsset(canada)
  render(PlayerBar)
  const user = userEvent.setup()
  const button = (name: string) => screen.getByRole('button', { name })
  expect(screen.getByRole('status')).toHaveTextContent('Fetching')
  expect(button('Play')).toBeDisabled()
  const position = screen.getByRole('slider', { name: 'Position' })
  expect(position).toBeDisabled()
  FakeAudio.last.tell('playing')
  FakeAudio.last.tell('timeupdate', { currentTime: 61.9 })
  await waitFor(() => expect(button('Pause')).toBeEnabled())
  expect(screen.getByRole('link', { name: 'Canada' })).toHaveAttribute('href', '/recordings/c1')
  expect(screen.getByRole('link', { name: 'Trust' })).toHaveAttribute('href', '/releases/r1')
  expect(position).toHaveAttribute('aria-valuetext', '1:01 of 3:43')

  // Dragging only seeks when the slider is let go.
  await fireEvent.input(position, { target: { value: '120000' } })
  FakeAudio.last.tell('timeupdate', { currentTime: 63 })
  expect(position).toHaveAttribute('aria-valuetext', '2:00 of 3:43')
  expect(FakeAudio.last.currentTime).toBe(63)
  await fireEvent.change(position, { target: { value: '120000' } })
  expect(FakeAudio.last.currentTime).toBe(120)

  await fireEvent.input(screen.getByRole('slider', { name: 'Volume' }), {
    target: { value: '0.4' },
  })
  expect(FakeAudio.last.volume).toBe(0.4)
  await user.click(button('Mute'))
  expect(button('Mute')).toHaveAttribute('aria-pressed', 'true')
  await user.click(button('Pause'))
  expect(await screen.findByRole('button', { name: 'Play' })).toBeVisible()
  FakeAudio.last.tell('error')
  expect(await screen.findByRole('alert')).toHaveTextContent('cannot be played')
  await user.click(button('Stop'))
  expect(player.snapshot.status).toBe('idle')
})

const track = {
  id: 't1',
  mbid: null,
  release_id: 'r1',
  recording_id: 'c1',
  disc_number: 1,
  position: 1,
  title: 'Canada',
  duration_ms: 223_000,
  artist: null,
  playable_asset_id: 'f1',
}
const trust = {
  ...release('r1', 'Trust'),
  release_group: null,
  artist: artist('a1', 'Low'),
  external_ids: [],
  tracks: [
    track,
    { ...track, id: 't2', recording_id: 'c2', title: 'Candy Girl', playable_asset_id: null },
  ],
}

test('tracks with a file can be played from a release', async () => {
  const client = connect()
  show(client, TrackList, { release: trust })
  const user = userEvent.setup()
  expect(screen.queryByRole('button', { name: 'Play Candy Girl' })).toBeNull()
  await user.click(screen.getByRole('button', { name: 'Play Canada' }))
  expect(player.snapshot.track).toEqual(canada)
  FakeAudio.last.tell('playing')
  await user.click(await screen.findByRole('button', { name: 'Pause Canada' }))
  await user.click(await screen.findByRole('button', { name: 'Play Canada' }))
  expect(FakeAudio.last.play).toHaveBeenCalledTimes(2)
})

test('recordings and search results can be played', async () => {
  const file = { id: 'f2', codec: 'mp3', byte_size: 5, duration_ms: 9, volumes: [] }
  const client = connect({
    getRecording: {
      ...recording,
      artist: artist('a1', 'Low'),
      releases: [release('r1', 'Trust')],
      playable_asset_id: 'f1',
    },
    listFiles: [file],
    search: {
      artists: [],
      release_groups: [],
      composers: [],
      releases: [],
      recordings: [recording, { ...recording, id: 'c2', title: 'Candy Girl' }],
      tracks: [],
      inbox_items: [],
      playable_recordings: ['c1'],
    },
  })
  const user = userEvent.setup()
  const view = show(client, RecordingView, { id: 'c1' })
  await user.click(await screen.findByRole('button', { name: 'Play Canada' }))
  expect(player.snapshot.track).toEqual(canada)
  await user.click(screen.getByRole('button', { name: 'Play the mp3 file' }))
  expect(player.snapshot.track?.asset_id).toBe('f2')
  view.unmount()

  await player.stop()
  router.go('/search?q=can')
  show(client, SearchView)
  await user.click(await screen.findByRole('button', { name: 'Play Canada' }))
  await waitFor(() => expect(player.snapshot.track).toEqual(canada))
  expect(screen.queryByRole('button', { name: 'Play Candy Girl' })).toBeNull()
})
