import { errorMessage, type DsotClient, type PlaybackTrack } from '../client'
import type { Driver, Report } from './driver'

const FAILED =
  'This file cannot be played. Maybe the device that has it is offline, ' +
  'or this browser does not know the format.'

/** Plays with the browser, which gets the file from the server. */
export class WebDriver implements Driver {
  private audio: HTMLAudioElement | undefined
  private volume = 1
  private muted = false
  /** Counts what was asked for, to ignore late answers. */
  private wish = 0

  constructor(
    private readonly client: DsotClient,
    private readonly report: Report,
  ) {}

  async play(track: PlaybackTrack): Promise<void> {
    this.wish += 1
    const audio = (this.audio ??= this.create())
    audio.src = this.client.streamUrl(track.asset_id)
    await this.start(audio)
  }

  async playRecording(id: string): Promise<void> {
    const wish = ++this.wish
    this.silence()
    try {
      const recording = await this.client.getRecording(id)
      if (wish !== this.wish) return
      const release = recording.releases[0]
      if (recording.playable_asset_id === null) throw new Error('It has no audio file.')
      const track: PlaybackTrack = {
        asset_id: recording.playable_asset_id,
        recording_id: id,
        title: recording.title,
        artist: recording.artist?.name ?? null,
        release_id: release?.id ?? null,
        release_title: release?.title ?? null,
        duration_ms: recording.duration_ms,
      }
      this.report({ track, duration_ms: track.duration_ms })
      await this.play(track)
    } catch (error) {
      if (wish === this.wish) this.report({ status: 'error', error: errorMessage(error) })
    }
  }

  async pause(): Promise<void> {
    this.audio?.pause()
  }

  async resume(): Promise<void> {
    if (this.audio) await this.start(this.audio)
  }

  async stop(): Promise<void> {
    this.wish += 1
    this.silence()
  }

  async seek(positionMs: number): Promise<void> {
    if (!this.audio) return
    this.audio.currentTime = positionMs / 1000
    this.report({ position_ms: positionMs })
  }

  async setVolume(volume: number): Promise<void> {
    this.volume = volume
    if (this.audio) this.audio.volume = volume
  }

  async setMuted(muted: boolean): Promise<void> {
    this.muted = muted
    if (this.audio) this.audio.muted = muted
  }

  /** Also ends the download. */
  private silence(): void {
    if (!this.audio) return
    this.audio.pause()
    this.audio.removeAttribute('src')
    this.audio.load()
  }

  private async start(audio: HTMLAudioElement): Promise<void> {
    const wish = this.wish
    try {
      await audio.play()
    } catch (error) {
      const { name } = error as Error
      // Something else was asked for before it could begin.
      if (wish !== this.wish || name === 'AbortError') return
      const message =
        name === 'NotAllowedError'
          ? 'The browser did not allow it to start. Press play again.'
          : FAILED
      this.report({ status: 'error', error: message })
    }
  }

  private create(): HTMLAudioElement {
    const audio = new Audio()
    audio.volume = this.volume
    audio.muted = this.muted
    const on = (event: string, handler: () => void) =>
      audio.addEventListener(event, () => {
        // It still reports about the old file after a stop.
        if (audio.hasAttribute('src')) handler()
      })
    on('playing', () => this.report({ status: 'playing', error: null }))
    on('waiting', () => this.report({ status: 'fetching' }))
    on('pause', () => {
      if (!audio.ended) this.report({ status: 'paused' })
    })
    on('timeupdate', () => this.report({ position_ms: audio.currentTime * 1000 }))
    on('durationchange', () => {
      if (Number.isFinite(audio.duration)) this.report({ duration_ms: audio.duration * 1000 })
    })
    on('ended', () => this.report({ status: 'stopped', position_ms: 0 }))
    on('error', () => this.report({ status: 'error', position_ms: 0, error: FAILED }))
    return audio
  }
}
