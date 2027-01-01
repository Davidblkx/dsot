import type { ListItem, PlaybackSnapshot, PlaybackTrack } from '../client'

/** Makes the sound. Everything else about a player is the same everywhere. */
export interface Driver {
  play(track: PlaybackTrack): Promise<void>
  playItem(queue: string, item: ListItem): Promise<void>
  /** Only if it goes through a queue by itself. */
  skip?(forward: boolean): Promise<void>
  pause(): Promise<void>
  resume(): Promise<void>
  stop(): Promise<void>
  seek(positionMs: number): Promise<void>
  setVolume(volume: number): Promise<void>
  setMuted(muted: boolean): Promise<void>
}

/** What is known of an item before it plays. */
export const trackOf = (item: ListItem): PlaybackTrack => ({
  asset_id: item.playable_asset_id ?? '',
  recording_id: item.recording_id,
  title: item.title,
  artist: item.artist,
  release_id: item.release_id,
  release_title: item.release_title,
  duration_ms: item.duration_ms,
})

/** Tells the player what changed. */
export type Report = (changes: Partial<PlaybackSnapshot>) => void
