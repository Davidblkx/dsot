import type { PlaybackSnapshot, PlaybackTrack } from '../client'

/** Makes the sound. Everything else about a player is the same everywhere. */
export interface Driver {
  play(track: PlaybackTrack): Promise<void>
  /** Play the best file of a recording. */
  playRecording(id: string): Promise<void>
  pause(): Promise<void>
  resume(): Promise<void>
  stop(): Promise<void>
  seek(positionMs: number): Promise<void>
  setVolume(volume: number): Promise<void>
  setMuted(muted: boolean): Promise<void>
}

/** Tells the player what changed. */
export type Report = (changes: Partial<PlaybackSnapshot>) => void
