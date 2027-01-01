import type { AlbumSummary, Id, Release, ReleaseGroup } from './client'

/** The types of albums, and how people call them. */
export const ALBUM_TYPES: Record<string, string> = {
  album: 'Studio album',
  live: 'Live album',
  ep: 'EP',
  single: 'Single',
  compilation: 'Compilation',
  soundtrack: 'Soundtrack',
  broadcast: 'Broadcast',
  other: 'Other',
  unknown: 'Unknown',
}

export const typeName = (type: string): string => ALBUM_TYPES[type] ?? type

/** Studio albums are what one expects, so nothing is said about them. */
export const isNotable = (type: string): boolean => type !== 'album' && type !== 'unknown'

/** Opens the default or only release, or else a page to choose one. */
export const albumLink = (album: AlbumSummary): string =>
  album.effective_release_id === null
    ? `/albums/${album.id}`
    : `/releases/${album.effective_release_id}`

/** The same for an album whose releases are not known here. */
export const openAlbum = (album: ReleaseGroup): string => `/albums/${album.id}?open=1`

/** What tells the editions of an album apart. */
export const releaseFacts = (release: Release): string =>
  [release.release_date, release.country, release.format, release.label].filter(Boolean).join(' · ')

/** Of an edition among the others of its album. */
export const editionName = (release: Release): string =>
  [release.release_date?.slice(0, 4), release.country, release.format]
    .filter(Boolean)
    .join(' · ') || release.title

/** Like ids, which are in the order in which entries were created. */
export const newestFirst = (a: { id: Id }, b: { id: Id }): number =>
  a.id < b.id ? 1 : a.id > b.id ? -1 : 0

/** Those without a year are last. */
export const byYear = (a: AlbumSummary, b: AlbumSummary): number =>
  (a.effective_year ?? Infinity) - (b.effective_year ?? Infinity) || byTitle(a, b)

export const byTitle = (a: AlbumSummary, b: AlbumSummary): number => a.title.localeCompare(b.title)
