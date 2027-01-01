import { ApiClientError, type Capabilities, type DsotClient } from './index'
import type * as T from './types'

type Query = { [name: string]: string | number | undefined }

interface Options {
  baseUrl?: string
  /** Called if the session is over. */
  onUnauthorized?: () => void
  fetch?: typeof fetch
}

const notInTheBrowser = () =>
  Promise.reject(new ApiClientError(404, 'not_found', 'Only the desktop app updates itself.'))

const playsByItself = () =>
  Promise.reject(new ApiClientError(404, 'not_found', 'The browser plays files by itself.'))

export class HttpDsotClient implements DsotClient {
  readonly capabilities: Capabilities = {
    mode: 'web',
    supportsAuth: true,
    canPickNativeFolder: false,
    canOpenRemoteServer: false,
    supportsUpdates: false,
  }

  constructor(private readonly options: Options = {}) {}

  private async request<R>(method: string, path: string, body?: unknown): Promise<R> {
    const send = this.options.fetch ?? fetch
    let response: Response
    try {
      response = await send(`${this.options.baseUrl ?? ''}/api/v1${path}`, {
        method,
        credentials: 'same-origin',
        ...(body !== undefined && {
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(body),
        }),
      })
    } catch {
      throw new ApiClientError(0, 'unreachable', 'The DSOT server cannot be reached.')
    }
    const text = await response.text()
    if (response.ok) return parse(text) as R

    const { error } = (parse(text) ?? {}) as {
      error?: { code?: string; message?: string; details?: unknown }
    }
    // A wrong password is no reason to leave the login.
    if (response.status === 401 && path !== '/auth/login') this.options.onUnauthorized?.()
    throw new ApiClientError(
      response.status,
      error?.code ?? 'unknown',
      error?.message ?? `The server answered with status ${response.status}.`,
      error?.details,
    )
  }

  private get<R>(path: string, query: Query = {}): Promise<R> {
    const params = new URLSearchParams()
    for (const [name, value] of Object.entries(query)) {
      if (value !== undefined && value !== '') params.set(name, String(value))
    }
    return this.request<R>('GET', params.size > 0 ? `${path}?${params}` : path)
  }

  private post<R>(path: string, body?: unknown): Promise<R> {
    return this.request<R>('POST', path, body)
  }

  private async delete(path: string, id: string): Promise<void> {
    await this.request('DELETE', at(path, id))
  }

  health = () => this.get<T.Health>('/health')
  setupPassword = (password: string) => this.post<void>('/auth/setup', { password })
  login = (password: string) => this.post<void>('/auth/login', { password })
  logout = () => this.post<void>('/auth/logout')
  listTokens = () => this.get<T.ApiToken[]>('/auth/tokens')
  createToken = (name: string) => this.post<T.NewApiToken>('/auth/tokens', { name })
  revokeToken = (id: string) => this.delete('/auth/tokens', id)

  search = (q: string) => this.get<T.SearchResults>('/search', { q })
  listArtists = () => this.get<T.ArtistSummary[]>('/artists')
  getArtist = (id: T.Id) => this.get<T.ArtistDetails>(at('/artists', id))
  createArtist = (input: T.ArtistInput) => this.post<T.Artist>('/artists', input)
  updateArtist = (id: T.Id, patch: Partial<T.ArtistInput>) =>
    this.request<T.Artist>('PATCH', at('/artists', id), patch)
  addArtistAlias = (id: T.Id, name: string) =>
    this.post<T.ArtistAlias>(`${at('/artists', id)}/aliases`, { name })
  deleteArtist = (id: T.Id) => this.delete('/artists', id)
  duplicateArtistGroups = () => this.get<T.DuplicateArtistGroup[]>('/artists/duplicates')
  mergeArtists = (request: T.MergeArtistsRequest) =>
    this.post<T.MergeArtistsReport>('/artists/merge', request)
  enrichArtist = (id: T.Id, request: T.EnrichArtistRequest) =>
    this.post<T.EnrichArtistReport>(`${at('/artists', id)}/enrich`, request)
  listReleaseGroups = (artist?: T.Id) => this.get<T.ReleaseGroup[]>('/release-groups', { artist })
  getReleaseGroup = (id: T.Id) => this.get<T.ReleaseGroupDetails>(at('/release-groups', id))
  createReleaseGroup = (input: T.ReleaseGroupInput) =>
    this.post<T.ReleaseGroup>('/release-groups', input)
  deleteReleaseGroup = (id: T.Id) => this.delete('/release-groups', id)
  listReleases = (filter: T.ReleaseFilter = {}) => this.get<T.Release[]>('/releases', { ...filter })
  getRelease = (id: T.Id) => this.get<T.ReleaseDetails>(at('/releases', id))
  createRelease = (input: T.ReleaseInput) => this.post<T.Release>('/releases', input)
  deleteRelease = (id: T.Id) => this.delete('/releases', id)
  listAlbums = () => this.get<T.AlbumSummary[]>('/albums')
  updateReleaseGroup = (id: T.Id, patch: T.ReleaseGroupPatch) =>
    this.request<T.ReleaseGroup>('PATCH', at('/release-groups', id), patch)
  setAlbumComposers = (id: T.Id, composer_ids: T.Id[]) =>
    this.request<T.Composer[]>('PUT', `${at('/release-groups', id)}/composers`, { composer_ids })
  addAlbumContributor = (id: T.Id, artist_id: T.Id) =>
    this.post<T.Artist[]>(`${at('/release-groups', id)}/contributors`, { artist_id })
  removeAlbumContributor = (id: T.Id, artistId: T.Id) =>
    this.request<T.Artist[]>('DELETE', at(`${at('/release-groups', id)}/contributors`, artistId))
  listComposers = () => this.get<T.ComposerSummary[]>('/composers')
  getComposer = (id: T.Id) => this.get<T.ComposerDetails>(at('/composers', id))
  createComposer = (input: T.ComposerInput) => this.post<T.Composer>('/composers', input)
  updateComposer = (id: T.Id, patch: Partial<T.ComposerInput>) =>
    this.request<T.Composer>('PATCH', at('/composers', id), patch)
  deleteComposer = (id: T.Id) => this.delete('/composers', id)

  listPlaylists = () => this.get<T.PlaylistSummary[]>('/playlists')
  getPlaylist = (id: T.Id) => this.get<T.PlaylistDetails>(at('/playlists', id))
  createPlaylist = (input: T.PlaylistInput) => this.post<T.PlaylistDetails>('/playlists', input)
  updatePlaylist = (id: T.Id, patch: T.PlaylistPatch) =>
    this.request<T.Playlist>('PATCH', at('/playlists', id), patch)
  deletePlaylist = (id: T.Id) => this.delete('/playlists', id)
  duplicatePlaylist = (id: T.Id, name?: string) =>
    this.post<T.PlaylistDetails>(`${at('/playlists', id)}/duplicate`, { name })
  addToPlaylist = (id: T.Id, recording_ids: T.Id[]) =>
    this.post<T.PlaylistDetails>(`${at('/playlists', id)}/items`, { recording_ids })
  addReleaseToPlaylist = (id: T.Id, release_id: T.Id) =>
    this.post<T.PlaylistDetails>(`${at('/playlists', id)}/items`, { release_id })
  removePlaylistItem = (id: T.Id, itemId: T.Id) =>
    this.request<T.PlaylistDetails>('DELETE', at(`${at('/playlists', id)}/items`, itemId))
  reorderPlaylistItem = (id: T.Id, item_id: T.Id, new_index: number) =>
    this.post<T.PlaylistDetails>(`${at('/playlists', id)}/reorder`, { item_id, new_index })

  listQueues = () => this.get<T.QueueSummary[]>('/queues')
  activeQueue = () => this.get<T.QueueDetails | null>('/queues/active')
  getQueue = (id: T.Id) => this.get<T.QueueDetails>(at('/queues', id))
  startQueue = (request: T.StartQueueRequest) => this.post<T.QueueDetails>('/queues/start', request)
  enqueue = (recording_ids: T.Id[], next: boolean) =>
    this.post<T.QueueDetails>('/queues/enqueue', { recording_ids, next })
  resumeQueue = (id: T.Id) => this.post<T.QueueDetails>(`${at('/queues', id)}/resume`)
  removeQueueItem = (id: T.Id, itemId: T.Id) =>
    this.request<T.QueueDetails>('DELETE', at(`${at('/queues', id)}/items`, itemId))
  reorderQueueItem = (id: T.Id, item_id: T.Id, new_index: number) =>
    this.post<T.QueueDetails>(`${at('/queues', id)}/reorder`, { item_id, new_index })
  shuffleQueue = (id: T.Id) => this.post<T.QueueDetails>(`${at('/queues', id)}/shuffle`)
  setQueueLoop = (id: T.Id, mode: T.LoopMode) =>
    this.request<T.QueueDetails>('PUT', `${at('/queues', id)}/loop`, { mode })
  setActiveQueueItem = (id: T.Id, item_id: T.Id) =>
    this.request<T.QueueDetails>('PUT', `${at('/queues', id)}/active-item`, { item_id })
  nextQueueItem = (id: T.Id, step: T.QueueStep) =>
    this.post<T.ListItem | null>(`${at('/queues', id)}/next`, step)
  previousQueueItem = (id: T.Id, step: T.QueueStep) =>
    this.post<T.ListItem | null>(`${at('/queues', id)}/previous`, step)
  syncQueueToPlaylist = (id: T.Id, playlist_id: T.Id) =>
    this.post<T.QueueDetails>(`${at('/queues', id)}/sync-playlist`, { playlist_id })
  saveQueueAsPlaylist = (id: T.Id, name: string) =>
    this.post<T.PlaylistDetails>(`${at('/queues', id)}/save-playlist`, { name })
  deleteQueue = (id: T.Id) => this.delete('/queues', id)

  editionCandidates = (release: T.Id) =>
    this.get<T.EditionCandidatesReport>(`${at('/releases', release)}/edition-candidates`)
  previewVirtualEdition = (release: T.Id, provider: string, external_id: string) =>
    this.post<T.VirtualEditionPreview>(`${at('/releases', release)}/virtual-edition/preview`, {
      provider,
      external_id,
    })
  createVirtualEdition = (release: T.Id, request: T.CreateVirtualEditionRequest) =>
    this.post<T.ReleaseDetails>(`${at('/releases', release)}/virtual-edition`, request)
  listRecordings = () => this.get<T.Recording[]>('/recordings')
  getRecording = (id: T.Id) => this.get<T.RecordingDetails>(at('/recordings', id))
  createRecording = (input: T.RecordingInput) => this.post<T.Recording>('/recordings', input)
  deleteRecording = (id: T.Id) => this.delete('/recordings', id)
  listTracks = (release?: T.Id) => this.get<T.Track[]>('/tracks', { release })
  createTrack = (input: T.TrackInput) => this.post<T.Track>('/tracks', input)
  deleteTrack = (id: T.Id) => this.delete('/tracks', id)

  catalogProviders = () => this.get<T.CatalogProvider[]>('/catalog/providers')
  catalogSearch = (query: T.CatalogQuery) =>
    this.get<T.CatalogSearchReport>('/catalog/search', { ...query })
  catalogImport = (release_ref: string) =>
    this.post<T.ImportedRelease>('/catalog/import', { release_ref })
  searchCatalogArtists = (q: string, provider?: string, limit?: number) =>
    this.get<T.CatalogArtistSearchReport>('/catalog/artists/search', { q, provider, limit })
  lookupCatalogArtist = (provider: string, externalId: string) =>
    this.get<T.CatalogArtistDetails>(at(at('/catalog/artists', provider), externalId))

  streamUrl = (assetId: T.Id) =>
    `${this.options.baseUrl ?? ''}/api/v1${at('/files', assetId)}/stream`
  playbackPlay = playsByItself
  playbackPlayRecording = playsByItself
  playbackPlayQueueItem = playsByItself
  playbackNext = playsByItself
  playbackPrevious = playsByItself
  playbackPause = playsByItself
  playbackResume = playsByItself
  playbackStop = playsByItself
  playbackSeek = playsByItself
  playbackSetVolume = playsByItself
  playbackSetMuted = playsByItself
  playbackState = playsByItself

  listTasks = () => this.get<T.TaskInfo[]>('/tasks')
  cancelTask = async (id: number) =>
    (await this.post<{ cancelled: boolean }>(`/tasks/${id}/cancel`)).cancelled
  clearFinishedTasks = async () => (await this.post<{ cleared: number }>('/tasks/clear')).cleared

  listInbox = (status?: T.InboxStatus) => this.get<T.InboxEntry[]>('/inbox', { status })
  createInboxItem = (kind: T.InboxKind, content: string) =>
    this.post<T.InboxEntry>('/inbox', { kind, content })
  resolveInboxItem = (id: T.Id, target_id: T.Id) =>
    this.post<T.InboxEntry>(`${at('/inbox', id)}/resolve`, { target_id })
  failInboxItem = (id: T.Id) => this.post<T.InboxEntry>(`${at('/inbox', id)}/fail`)
  reopenInboxItem = (id: T.Id) => this.post<T.InboxEntry>(`${at('/inbox', id)}/reopen`)
  deleteInboxItem = (id: T.Id) => this.delete('/inbox', id)

  storageStatus = () => this.get<T.StorageStatus[]>('/storage/status')
  storageScan = (request: T.ScanRequest = {}) => this.post<T.ScanReport>('/storage/scan', request)
  storageOrganize = (request: T.OrganizeRequest) =>
    this.post<T.OrganizeReport>('/storage/organize', request)
  mirrorStatus = () => this.get<T.MirrorStatus>('/storage/mirror/status')
  mirrorNow = (volume?: string) => this.post<T.MirrorReport>('/storage/mirror', { volume })
  findDanglingFiles = (volume?: string) =>
    this.get<T.DanglingFilesReport>('/storage/dangling', { volume })
  deleteDanglingFiles = (files: T.DanglingFileRef[]) =>
    this.post<T.DeleteDanglingReport>('/storage/dangling/delete', { files })
  importDirectory = (request: T.ImportRequest) =>
    this.post<T.ImportReport>('/files/import', request)
  listFiles = (filter: T.FileFilter = {}) => this.get<T.FileSummary[]>('/files', { ...filter })
  getFile = (id: T.Id) => this.get<T.FileDetails>(at('/files', id))
  pinFile = (id: T.Id, fetch = true) =>
    this.post<T.FileDetails>(`${at('/files', id)}/pin`, { fetch })
  unpinFile = (id: T.Id) => this.request<T.FileDetails>('DELETE', `${at('/files', id)}/pin`)
  cacheStats = () => this.get<T.CacheStatus>('/files/cache')
  cachePrune = (max_bytes?: number) =>
    this.post<T.PruneReport>('/files/cache/prune', max_bytes === undefined ? {} : { max_bytes })

  listDevices = () => this.get<T.DeviceList>('/devices')
  createInvite = async () => (await this.post<{ ticket: string }>('/devices/invite')).ticket
  pairDevice = (ticket: string, replace = false) =>
    this.post<T.PairReport>('/devices/pair', { ticket, replace })
  unpairDevice = (id: string) => this.delete('/devices', id)
  syncNow = (target?: string) =>
    this.post<T.NetworkSyncReport>('/sync', target === undefined ? {} : { target })

  githubStatus = () => this.get<T.GitHubStatus>('/github/status')
  createGitHubIssue = (request: T.CreateGitHubIssueRequest) =>
    this.post<T.CreatedGitHubIssue>('/github/issues', request)

  checkForUpdate = notInTheBrowser
  installUpdate = notInTheBrowser

  getConfig = () => this.get<T.ConfigView>('/config')
  patchConfig = (patch: T.ConfigPatch) => this.request<T.ConfigChange>('PATCH', '/config', patch)
}

const at = (path: string, id: string) => `${path}/${encodeURIComponent(id)}`

function parse(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}
