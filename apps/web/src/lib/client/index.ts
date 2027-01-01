import type * as T from './types'

export type * from './types'

/** What depends on where the interface runs. */
export interface Capabilities {
  mode: 'web' | 'desktop'
  /** There is a password, and there are API tokens. */
  supportsAuth: boolean
  canPickNativeFolder: boolean
  canOpenRemoteServer: boolean
  /** The app can look for new versions of itself. */
  supportsUpdates: boolean
}

/** Everything the interface can ask DSOT to do, however it reaches it. */
export interface DsotClient {
  readonly capabilities: Capabilities

  health(): Promise<T.Health>
  setupPassword(password: string): Promise<void>
  login(password: string): Promise<void>
  logout(): Promise<void>
  listTokens(): Promise<T.ApiToken[]>
  createToken(name: string): Promise<T.NewApiToken>
  revokeToken(id: string): Promise<void>

  search(q: string): Promise<T.SearchResults>
  listArtists(): Promise<T.ArtistSummary[]>
  getArtist(id: T.Id): Promise<T.ArtistDetails>
  createArtist(input: T.ArtistInput): Promise<T.Artist>
  updateArtist(id: T.Id, patch: Partial<T.ArtistInput>): Promise<T.Artist>
  addArtistAlias(id: T.Id, name: string): Promise<T.ArtistAlias>
  deleteArtist(id: T.Id): Promise<void>
  /** Artists that may be the same. */
  duplicateArtistGroups(): Promise<T.DuplicateArtistGroup[]>
  /** Turn several artists into one. Files on disk stay as they are. */
  mergeArtists(request: T.MergeArtistsRequest): Promise<T.MergeArtistsReport>
  enrichArtist(id: T.Id, request: T.EnrichArtistRequest): Promise<T.EnrichArtistReport>
  listReleaseGroups(artist?: T.Id): Promise<T.ReleaseGroup[]>
  getReleaseGroup(id: T.Id): Promise<T.ReleaseGroupDetails>
  createReleaseGroup(input: T.ReleaseGroupInput): Promise<T.ReleaseGroup>
  deleteReleaseGroup(id: T.Id): Promise<void>
  listReleases(filter?: T.ReleaseFilter): Promise<T.Release[]>
  getRelease(id: T.Id): Promise<T.ReleaseDetails>
  createRelease(input: T.ReleaseInput): Promise<T.Release>
  deleteRelease(id: T.Id): Promise<void>
  listAlbums(): Promise<T.AlbumSummary[]>
  updateReleaseGroup(id: T.Id, patch: T.ReleaseGroupPatch): Promise<T.ReleaseGroup>
  /** Replace the composers of an album. Returns the new ones. */
  setAlbumComposers(id: T.Id, composerIds: T.Id[]): Promise<T.Composer[]>
  /** Returns all contributors of the album. */
  addAlbumContributor(id: T.Id, artistId: T.Id): Promise<T.Artist[]>
  /** Returns the contributors that are left. */
  removeAlbumContributor(id: T.Id, artistId: T.Id): Promise<T.Artist[]>
  listComposers(): Promise<T.ComposerSummary[]>
  getComposer(id: T.Id): Promise<T.ComposerDetails>
  createComposer(input: T.ComposerInput): Promise<T.Composer>
  /** An empty text removes an optional value. */
  updateComposer(id: T.Id, patch: Partial<T.ComposerInput>): Promise<T.Composer>
  deleteComposer(id: T.Id): Promise<void>
  /** Other releases of the same album in the catalogs. */
  editionCandidates(release: T.Id): Promise<T.EditionCandidatesReport>
  /** Match the tracks of an edition with those of a release. Saves nothing. */
  previewVirtualEdition(
    release: T.Id,
    provider: string,
    externalId: string,
  ): Promise<T.VirtualEditionPreview>
  /** Add an edition that plays the files of a release. No file is copied. */
  createVirtualEdition(
    release: T.Id,
    request: T.CreateVirtualEditionRequest,
  ): Promise<T.ReleaseDetails>
  listRecordings(): Promise<T.Recording[]>
  getRecording(id: T.Id): Promise<T.RecordingDetails>
  createRecording(input: T.RecordingInput): Promise<T.Recording>
  deleteRecording(id: T.Id): Promise<void>
  listTracks(release?: T.Id): Promise<T.Track[]>
  createTrack(input: T.TrackInput): Promise<T.Track>
  deleteTrack(id: T.Id): Promise<void>

  listPlaylists(): Promise<T.PlaylistSummary[]>
  getPlaylist(id: T.Id): Promise<T.PlaylistDetails>
  createPlaylist(input: T.PlaylistInput): Promise<T.PlaylistDetails>
  updatePlaylist(id: T.Id, patch: T.PlaylistPatch): Promise<T.Playlist>
  deletePlaylist(id: T.Id): Promise<void>
  duplicatePlaylist(id: T.Id, name?: string): Promise<T.PlaylistDetails>
  addToPlaylist(id: T.Id, recordingIds: T.Id[]): Promise<T.PlaylistDetails>
  /** Append everything on a release. */
  addReleaseToPlaylist(id: T.Id, releaseId: T.Id): Promise<T.PlaylistDetails>
  removePlaylistItem(id: T.Id, itemId: T.Id): Promise<T.PlaylistDetails>
  reorderPlaylistItem(id: T.Id, itemId: T.Id, newIndex: number): Promise<T.PlaylistDetails>

  /** The queues of all devices, the one changed last first. */
  listQueues(): Promise<T.QueueSummary[]>
  /** The queue that this device uses, or the server of this page. */
  activeQueue(): Promise<T.QueueDetails | null>
  getQueue(id: T.Id): Promise<T.QueueDetails>
  startQueue(request: T.StartQueueRequest): Promise<T.QueueDetails>
  /** Play recordings after the current one if they are `next`, or at the end. */
  enqueue(recordingIds: T.Id[], next: boolean): Promise<T.QueueDetails>
  /** Use a queue here, also one of another device. */
  resumeQueue(id: T.Id): Promise<T.QueueDetails>
  removeQueueItem(id: T.Id, itemId: T.Id): Promise<T.QueueDetails>
  reorderQueueItem(id: T.Id, itemId: T.Id, newIndex: number): Promise<T.QueueDetails>
  /** Put everything after the active item in a random order, for good. */
  shuffleQueue(id: T.Id): Promise<T.QueueDetails>
  setQueueLoop(id: T.Id, mode: T.LoopMode): Promise<T.QueueDetails>
  setActiveQueueItem(id: T.Id, itemId: T.Id): Promise<T.QueueDetails>
  /** Go to the next item with a file. `null` at the end. */
  nextQueueItem(id: T.Id, step: T.QueueStep): Promise<T.ListItem | null>
  previousQueueItem(id: T.Id, step: T.QueueStep): Promise<T.ListItem | null>
  /** Replace what is in a queue by a playlist, except for the active item. */
  syncQueueToPlaylist(id: T.Id, playlistId: T.Id): Promise<T.QueueDetails>
  saveQueueAsPlaylist(id: T.Id, name: string): Promise<T.PlaylistDetails>
  deleteQueue(id: T.Id): Promise<void>

  catalogProviders(): Promise<T.CatalogProvider[]>
  catalogSearch(query: T.CatalogQuery): Promise<T.CatalogSearchReport>
  /** Import a release named like `deezer:302127`. */
  catalogImport(releaseRef: string): Promise<T.ImportedRelease>
  /** Without a provider, all available catalogs are asked. */
  searchCatalogArtists(
    query: string,
    provider?: string,
    limit?: number,
  ): Promise<T.CatalogArtistSearchReport>
  lookupCatalogArtist(provider: string, externalId: string): Promise<T.CatalogArtistDetails>

  /** Where an audio element of a browser finds a file. */
  streamUrl(assetId: T.Id): string
  // The desktop app plays by itself; browsers cannot call these.
  /** Ends when it plays, failed, or something else is wanted by now. */
  playbackPlay(assetId: T.Id): Promise<T.PlaybackSnapshot>
  /** Play the best file of a recording that is available. */
  playbackPlayRecording(recordingId: T.Id): Promise<T.PlaybackSnapshot>
  /** Play an item of a queue, and then the ones after it. */
  playbackPlayQueueItem(queueId: T.Id, itemId: T.Id): Promise<T.PlaybackSnapshot>
  playbackNext(): Promise<T.PlaybackSnapshot>
  playbackPrevious(): Promise<T.PlaybackSnapshot>
  playbackPause(): Promise<T.PlaybackSnapshot>
  playbackResume(): Promise<T.PlaybackSnapshot>
  playbackStop(): Promise<T.PlaybackSnapshot>
  playbackSeek(positionMs: number): Promise<T.PlaybackSnapshot>
  /** From 0 to 1. */
  playbackSetVolume(volume: number): Promise<T.PlaybackSnapshot>
  playbackSetMuted(muted: boolean): Promise<T.PlaybackSnapshot>
  playbackState(): Promise<T.PlaybackSnapshot>

  /** Running tasks, then finished ones, the latest first. */
  listTasks(): Promise<T.TaskInfo[]>
  /** `false` if it is not running (any more). */
  cancelTask(id: number): Promise<boolean>
  /** Returns how many were forgotten. */
  clearFinishedTasks(): Promise<number>

  listInbox(status?: T.InboxStatus): Promise<T.InboxEntry[]>
  createInboxItem(kind: T.InboxKind, content: string): Promise<T.InboxEntry>
  resolveInboxItem(id: T.Id, targetId: T.Id): Promise<T.InboxEntry>
  failInboxItem(id: T.Id): Promise<T.InboxEntry>
  reopenInboxItem(id: T.Id): Promise<T.InboxEntry>
  deleteInboxItem(id: T.Id): Promise<void>

  storageStatus(): Promise<T.StorageStatus[]>
  storageScan(request?: T.ScanRequest): Promise<T.ScanReport>
  storageOrganize(request: T.OrganizeRequest): Promise<T.OrganizeReport>
  mirrorStatus(): Promise<T.MirrorStatus>
  /** Fill a managed storage, or all with `auto_mirror`. Can take very long. */
  mirrorNow(volume?: string): Promise<T.MirrorReport>
  /** Audio files that are not in the library, in one managed volume or in all. */
  findDanglingFiles(volume?: string): Promise<T.DanglingFilesReport>
  deleteDanglingFiles(files: T.DanglingFileRef[]): Promise<T.DeleteDanglingReport>
  importDirectory(request: T.ImportRequest): Promise<T.ImportReport>
  listFiles(filter?: T.FileFilter): Promise<T.FileSummary[]>
  getFile(id: T.Id): Promise<T.FileDetails>
  pinFile(id: T.Id, fetch?: boolean): Promise<T.FileDetails>
  unpinFile(id: T.Id): Promise<T.FileDetails>
  cacheStats(): Promise<T.CacheStatus>
  cachePrune(maxBytes?: number): Promise<T.PruneReport>

  listDevices(): Promise<T.DeviceList>
  createInvite(): Promise<string>
  /**
   * Join the library of another device. If there is one on this device, it has
   * to be replaced: without `replace` this fails with `library_not_empty` and a
   * `LocalDataSummary`, and the ticket can be used again.
   */
  pairDevice(ticket: string, replace?: boolean): Promise<T.PairReport>
  unpairDevice(id: string): Promise<void>
  /** Sync with one device, or with the whole network. */
  syncNow(target?: string): Promise<T.NetworkSyncReport>

  githubStatus(): Promise<T.GitHubStatus>
  createGitHubIssue(request: T.CreateGitHubIssueRequest): Promise<T.CreatedGitHubIssue>

  /** Only with `supportsUpdates`. */
  checkForUpdate(): Promise<T.UpdateInfo>
  /** Install the newest version and start it, which ends this one. */
  installUpdate(): Promise<void>

  getConfig(): Promise<T.ConfigView>
  patchConfig(patch: T.ConfigPatch): Promise<T.ConfigChange>

  /** Let the user choose a folder. `null` if they did not. */
  pickFolder?(): Promise<string | null>
  /** Open the interface of another DSOT server. */
  openRemoteServer?(url: string): Promise<void>
}

/** A failure reported by DSOT. `status` is that of HTTP, or 0 without an answer. */
export class ApiClientError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    readonly details?: unknown,
  ) {
    super(message)
    this.name = 'ApiClientError'
  }
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

interface TauriWindow {
  __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } }
}

/** Other windows of the desktop app show remote servers, which use HTTP. */
export function isDesktopWindow(scope: unknown = globalThis): boolean {
  const { __TAURI_INTERNALS__: tauri } = scope as TauriWindow
  return tauri?.metadata?.currentWindow?.label === 'main'
}

export async function createClient(onUnauthorized: () => void): Promise<DsotClient> {
  if (isDesktopWindow()) {
    const { TauriDsotClient } = await import('./tauri')
    return new TauriDsotClient()
  }
  const { HttpDsotClient } = await import('./http')
  return new HttpDsotClient({ onUnauthorized })
}
