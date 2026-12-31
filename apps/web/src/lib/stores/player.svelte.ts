import type { DsotClient, PlaybackSnapshot, PlaybackTrack } from '../client'
import { DesktopDriver } from '../player/desktop'
import type { Driver } from '../player/driver'
import { WebDriver } from '../player/web'

const VOLUME = 'dsot.player.volume'
const MUTED = 'dsot.player.muted'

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
  }
}

/** Plays one track at a time, in the browser or the desktop app. */
class PlayerStore {
  snapshot = $state.raw<PlaybackSnapshot>(silent())
  private driver: Driver | undefined

  /** Returns how to stop using the client. */
  connect(client: DsotClient): () => void {
    this.snapshot = silent()
    const isDesktop = client.capabilities.mode === 'desktop'
    const driver: Driver = new (isDesktop ? DesktopDriver : WebDriver)(client, (changes) => {
      // Volume and muting are decided here.
      const { volume, muted, status } = this.snapshot
      if (this.driver !== driver || status === 'idle') return
      this.snapshot = { ...this.snapshot, ...changes, volume, muted }
    })
    this.driver = driver
    void driver.setVolume(this.snapshot.volume)
    void driver.setMuted(this.snapshot.muted)
    return () => {
      void driver.stop()
      if (this.driver === driver) this.driver = undefined
      this.snapshot = silent()
    }
  }

  async playAsset(track: PlaybackTrack): Promise<void> {
    this.expect(track)
    await this.driver?.play(track)
  }

  async playRecording(id: string, title = ''): Promise<void> {
    this.expect({
      asset_id: '',
      recording_id: id,
      title,
      artist: null,
      release_id: null,
      release_title: null,
      duration_ms: null,
    })
    await this.driver?.playRecording(id)
  }

  async togglePlayPause(): Promise<void> {
    const { status, track } = this.snapshot
    if (status === 'playing') await this.driver?.pause()
    else if (status === 'paused') await this.driver?.resume()
    else if (status === 'fetching' || track === null) return
    else if (track.asset_id === '' && track.recording_id !== null)
      await this.playRecording(track.recording_id, track.title)
    else await this.playAsset(track)
  }

  async stop(): Promise<void> {
    const { volume, muted } = this.snapshot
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

  private expect(track: PlaybackTrack): void {
    this.snapshot = {
      ...this.snapshot,
      status: 'fetching',
      track,
      position_ms: 0,
      duration_ms: track.duration_ms,
      error: null,
    }
  }
}

export const player = new PlayerStore()
