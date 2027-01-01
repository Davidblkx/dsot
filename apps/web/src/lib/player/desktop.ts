import {
  errorMessage,
  type DsotClient,
  type ListItem,
  type PlaybackSnapshot,
  type PlaybackTrack,
} from '../client'
import type { Driver, Report } from './driver'

const POLL_MS = 250

/** The desktop app plays; this only tells it what, and asks how far it is. */
export class DesktopDriver implements Driver {
  private timer: ReturnType<typeof setTimeout> | undefined
  /** Counts requests, as answers can come in another order. */
  private asked = 0
  private answered = 0
  /** Tracks that are being started. */
  private starting = 0

  constructor(
    private readonly client: DsotClient,
    private readonly report: Report,
  ) {}

  play = (track: PlaybackTrack) => this.start(() => this.client.playbackPlay(track.asset_id))
  playItem = (queue: string, item: ListItem) =>
    this.start(() => this.client.playbackPlayQueueItem(queue, item.id))
  skip = (forward: boolean) =>
    this.start(() => (forward ? this.client.playbackNext() : this.client.playbackPrevious()))
  pause = () => this.ask(() => this.client.playbackPause())
  resume = () => this.ask(() => this.client.playbackResume())
  stop = () => this.ask(() => this.client.playbackStop())
  seek = (positionMs: number) => this.ask(() => this.client.playbackSeek(Math.round(positionMs)))
  setVolume = (volume: number) => this.ask(() => this.client.playbackSetVolume(volume))
  setMuted = (muted: boolean) => this.ask(() => this.client.playbackSetMuted(muted))

  /** Can take long, so watch how it goes in the meantime. */
  private async start(play: () => Promise<PlaybackSnapshot>): Promise<void> {
    this.starting += 1
    this.watch()
    try {
      await play()
    } catch (error) {
      this.report({ status: 'error', error: errorMessage(error) })
      return
    } finally {
      this.starting -= 1
    }
    await this.ask(() => this.client.playbackState())
  }

  private async ask(request: () => Promise<PlaybackSnapshot>): Promise<void> {
    const number = ++this.asked
    try {
      const snapshot = await request()
      if (number < this.answered) return
      this.answered = number
      const isActive = ['playing', 'fetching'].includes(snapshot.status)
      // Until the app knows of the new track, it tells about the old one.
      if (isActive || this.starting === 0) {
        const { queue_id = null, queue_item_id = null } = snapshot
        this.report({ ...snapshot, queue_id, queue_item_id })
      }
      const follows = snapshot.continues === true && snapshot.status !== 'paused'
      if (isActive || follows || this.starting > 0) this.watch()
      else clearTimeout(this.timer)
    } catch (error) {
      this.report({ error: errorMessage(error) })
      if (this.starting > 0) this.watch()
    }
  }

  private watch(): void {
    clearTimeout(this.timer)
    this.timer = setTimeout(() => void this.ask(() => this.client.playbackState()), POLL_MS)
  }
}
