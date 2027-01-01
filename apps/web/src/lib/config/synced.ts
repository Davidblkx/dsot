/** Sections of the configuration that all devices share, by tab of the settings. */
export const SYNCED_SECTIONS = {
  Playback: ['playback'],
  Catalogs: ['catalog', 'musicbrainz'],
  GitHub: ['github'],
}

export type SyncedTab = keyof typeof SYNCED_SECTIONS

export const isSynced = (tab: string): tab is SyncedTab => tab in SYNCED_SECTIONS
