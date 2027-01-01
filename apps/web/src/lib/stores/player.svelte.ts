import {
  ApiClientError,
  errorMessage,
  type DsotClient,
  type ListItem,
  type LoopMode,
  type PlaybackSnapshot,
  type PlaybackTrack,
  type QueueDetails,
  type StartQueueRequest,
} from '../client'
import { DesktopDriver } from '../player/desktop'
import { trackOf, type Driver } from '../player/driver'
import { WebDriver } from '../player/web'

const VOLUME = 'dsot.player.volume'
const MUTED = 'dsot.player.muted'

/** How often to look for changes that other devices made to the queue. */
const REFRESH_MS = 5000
/** Give up after so many tracks in a row that cannot be played. */
const MAX_FAILURES = 5
const LOOPS: LoopMode[] = ['off', 'queue', 'track']

const clamp = (volume: number) => Math.min(1, Math.max(0, volume))

function silent(): PlaybackSnapshot {
  const stored = Number.parseFloat(localStorage.getItem(VOLUME) ?? '1')
  return {
    status: 'idle',
    track: null,
    position_ms: 0,
    duration_ms: null,
    volume: Number.isNaN(stored) ? 1 : clamp(stored),
    muted: localStorage.getItem(MUTED) === 'true',
    error: null,
    queue_item_id: null,
  }
}

/** Until it is known what plays. */
const NOTHING: PlaybackTrack = {
  asset_id: '',
  recording_id: null,
  title: '',
  artist: null,
  release_id: null,
  release_title: null,
  duration_ms: null,
}

const isGone = (error: unknown) => error instanceof ApiClientError && error.status === 404

/** Plays a queue, or a single file, in the browser or the desktop app. */
class PlayerStore {
  snapshot = $state.raw<PlaybackSnapshot>(silent())
  /** The one that plays, or else the one that this device would go on with. */
  queue = $state.raw<QueueDetails | null>(null)
  private driver: Driver | undefined
  private client: DsotClient | undefined
  private timer: ReturnType<typeof setInterval> | undefined
  /** Changes whenever the user wants something else. */
  private wish = 0
  private failures = 0
  /** The user did not ask for this track, so another one can be tried. */
  private follows = false
  /** Steps are asked for one after the other, as each depends on the last. */
  private steps = Promise.resolve()

  /** Returns how to stop using the client. */
  connect(client: DsotClient): () => void {
    this.snapshot = silent()
    const isDesktop = client.capabilities.mode === 'desktop'
    const driver: Driver = new (isDesktop ? DesktopDriver : WebDriver)(client, (changes) => {
      // Volume and muting are decided here.
      const { volume, muted, status } = this.snapshot
      if (this.driver !== driver || status === 'idle') return
      const old = this.snapshot.queue_item_id
      this.snapshot = { ...this.snapshot, ...changes, volume, muted }
      if (this.snapshot.queue_item_id !== old) void this.refresh()
      if (!isDesktop && old !== null) this.goOn(changes.status)
    })
    this.driver = driver
    this.client = client
    this.timer = setInterval(() => {
      if (this.isInQueue) void this.refresh()
    }, REFRESH_MS)
    void driver.setVolume(this.snapshot.volume)
    void driver.setMuted(this.snapshot.muted)
    // Pages can be shown before there is a client to ask.
    void this.refresh()
    return () => {
      void driver.stop()
      if (this.driver !== driver) return
      clearInterval(this.timer)
      this.wish += 1
      this.driver = this.client = undefined
      this.snapshot = silent()
      this.queue = null
    }
  }

  private get isInQueue(): boolean {
    return this.snapshot.status !== 'idle' && this.snapshot.queue_item_id !== null
  }

  /** The item that plays, or else the one to go on with. */
  get currentItem(): string | null {
    return this.snapshot.queue_item_id ?? this.queue?.active_item_id ?? null
  }

  /** Start a queue and play it. */
  start(request: StartQueueRequest, title = ''): Promise<void> {
    return this.open((client) => client.startQueue(request), title)
  }

  /** Go on with a queue, also with one of another device. */
  resumeQueue(id: string): Promise<void> {
    return this.open((client) => client.resumeQueue(id))
  }

  private async open(
    request: (client: DsotClient) => Promise<QueueDetails>,
    title = '',
  ): Promise<void> {
    if (!this.client) return
    this.expect({ ...NOTHING, title })
    const wish = this.wish
    try {
      const queue = await request(this.client)
      if (wish !== this.wish) return
      this.queue = queue
      const item = queue.items.find(({ id }) => id === queue.active_item_id)
      if (item) await this.playItem(item)
      else this.fail('There is nothing in this queue.')
    } catch (error) {
      if (wish === this.wish) this.fail(errorMessage(error))
    }
  }

  /** Play an item of the queue, and then the ones after it. */
  async playItem(item: ListItem): Promise<void> {
    if (!this.queue || !this.driver || !this.client) return
    const { id } = this.queue
    this.expect(trackOf(item), item.id)
    this.queue = { ...this.queue, active_item_id: item.id }
    const isDesktop = this.driver.skip !== undefined
    // The desktop app does this by itself.
    if (!isDesktop) {
      this.client.setActiveQueueItem(id, item.id).catch((error: unknown) => {
        if (!isGone(error)) console.warn('cannot save which track plays', error)
      })
    }
    await this.driver.playItem(id, item)
  }

  next = (): Promise<void> => this.skip(true)
  previous = (): Promise<void> => this.skip(false)

  private async skip(forward: boolean): Promise<void> {
    if (!this.queue || !this.driver) return
    this.failures = 0
    if (!this.driver.skip) return this.step(forward, false)
    this.wish += 1
    this.snapshot = { ...this.snapshot, status: 'fetching', error: null }
    await this.driver.skip(forward)
  }

  /** Only in browsers: what to do after a track. */
  private goOn(status: PlaybackSnapshot['status'] | undefined): void {
    if (status === 'playing') this.failures = 0
    if (status === 'stopped') void this.step(true, true)
    if (status === 'error' && this.follows && ++this.failures < MAX_FAILURES) {
      void this.step(true, false, true)
    }
  }

  /** Go to another item. Without one, a track that ended just stays. */
  private step(forward: boolean, ended: boolean, follows = ended): Promise<void> {
    const wish = this.wish
    this.steps = this.steps.then(async () => {
      const { client, queue } = this
      if (!client || !queue || (follows && wish !== this.wish)) return
      const before = this.wish
      const step = { from: this.snapshot.queue_item_id ?? null, ended }
      try {
        const item = forward
          ? await client.nextQueueItem(queue.id, step)
          : await client.previousQueueItem(queue.id, step)
        if (before !== this.wish) return
        if (item === null) return follows ? undefined : await this.stop()
        this.expect(trackOf(item), item.id)
        this.follows = follows
        this.queue = { ...queue, active_item_id: item.id }
        void this.driver?.playItem(queue.id, item)
      } catch (error) {
        if (before !== this.wish) return
        // Another device deleted the queue.
        if (isGone(error)) this.queue = null
        else this.fail(errorMessage(error))
      }
    })
    return this.steps
  }

  /** Ask for the queue again, as other devices can change it. */
  async refresh(): Promise<void> {
    const { client, queue } = this
    if (!client) return
    try {
      const isPlaying = this.isInQueue && queue !== null
      const latest = isPlaying ? await client.getQueue(queue.id) : await client.activeQueue()
      // Else the user did something in the meantime, which counts.
      if (this.client === client && this.queue === queue) this.queue = latest
    } catch (error) {
      if (isGone(error) && this.queue === queue) this.queue = null
    }
  }

  /** Change the queue. Throws if that fails. */
  async change(
    action: (client: DsotClient, queue: QueueDetails) => Promise<QueueDetails>,
  ): Promise<void> {
    if (this.client && this.queue) this.queue = await action(this.client, this.queue)
  }

  /** Add recordings to the queue that is used here. Throws if that fails. */
  async enqueue(recordings: string[], next: boolean): Promise<void> {
    if (!this.client) return
    const changed = await this.client.enqueue(recordings, next)
    if (!this.isInQueue || this.queue?.id === changed.id) this.queue = changed
  }

  async toggleLoop(): Promise<void> {
    await this.change((client, { id, loop_mode }) => {
      const mode = LOOPS[(LOOPS.indexOf(loop_mode) + 1) % LOOPS.length] ?? 'off'
      return client.setQueueLoop(id, mode)
    })
  }

  private fail(error: string): void {
    this.snapshot = { ...this.snapshot, status: 'error', error }
  }

  /** Play a single file, without changing the queue. */
  async playAsset(track: PlaybackTrack): Promise<void> {
    this.expect(track)
    await this.driver?.play(track)
  }

  async togglePlayPause(): Promise<void> {
    const { status, track } = this.snapshot
    if (status === 'playing') await this.driver?.pause()
    else if (status === 'paused') await this.driver?.resume()
    else if (status === 'fetching' || track === null) return
    else {
      const item = this.queue?.items.find(({ id }) => id === this.snapshot.queue_item_id)
      if (item) await this.playItem(item)
      else if (track.asset_id !== '') await this.playAsset(track)
    }
  }

  async stop(): Promise<void> {
    const { volume, muted } = this.snapshot
    this.wish += 1
    this.snapshot = { ...silent(), volume, muted }
    await this.driver?.stop()
  }

  async seek(positionMs: number): Promise<void> {
    await this.driver?.seek(positionMs)
  }

  async setVolume(volume: number): Promise<void> {
    this.snapshot = { ...this.snapshot, volume: clamp(volume) }
    localStorage.setItem(VOLUME, String(this.snapshot.volume))
    await this.driver?.setVolume(this.snapshot.volume)
  }

  async toggleMute(): Promise<void> {
    this.snapshot = { ...this.snapshot, muted: !this.snapshot.muted }
    localStorage.setItem(MUTED, String(this.snapshot.muted))
    await this.driver?.setMuted(this.snapshot.muted)
  }

  /** Whether the player has this recording, or this file of it. */
  isCurrent(recording: string, asset?: string): boolean {
    const { status, track } = this.snapshot
    if (track === null || status === 'stopped' || status === 'error') return false
    return track.recording_id === recording && (asset === undefined || track.asset_id === asset)
  }

  private expect(track: PlaybackTrack, item: string | null = null): void {
    this.wish += 1
    this.follows = false
    this.snapshot = {
      ...this.snapshot,
      status: 'fetching',
      track,
      position_ms: 0,
      duration_ms: track.duration_ms,
      error: null,
      queue_item_id: item,
    }
  }
}

export const player = new PlayerStore()
