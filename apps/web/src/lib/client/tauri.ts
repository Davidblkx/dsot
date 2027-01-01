import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

import { ApiClientError, type Capabilities, type DsotClient } from './index'
import type * as T from './types'

/** Run a command of `apps/desktop/src-tauri/src/commands`. */
async function call<R>(command: string, args: Record<string, unknown> = {}): Promise<R> {
  try {
    return await invoke<R>(command, args)
  } catch (error) {
    const {
      status = 500,
      code = 'internal',
      message = String(error),
      details,
    } = (typeof error === 'object' && error !== null ? error : {}) as {
      status?: number
      code?: string
      message?: string
      details?: unknown
    }
    throw new ApiClientError(status, code, message, details)
  }
}

const notNeeded = () =>
  Promise.reject(new ApiClientError(404, 'not_found', 'The desktop app has no login.'))

/** DSOT inside of the desktop app. */
export class TauriDsotClient implements DsotClient {
  readonly capabilities: Capabilities = {
    mode: 'desktop',
    supportsAuth: false,
    canPickNativeFolder: true,
    canOpenRemoteServer: true,
    supportsUpdates: true,
  }

  health = () => call<T.Health>('health')
  setupPassword = notNeeded
  login = notNeeded
  logout = notNeeded
  listTokens = notNeeded
  createToken = notNeeded
  revokeToken = notNeeded

  search = (q: string) => call<T.SearchResults>('search', { q })
  listArtists = () => call<T.ArtistSummary[]>('list_artists')
  getArtist = (id: T.Id) => call<T.ArtistDetails>('get_artist', { id })
  createArtist = (input: T.ArtistInput) => call<T.Artist>('create_artist', { input })
  updateArtist = (id: T.Id, patch: Partial<T.ArtistInput>) =>
    call<T.Artist>('update_artist', { id, patch })
  addArtistAlias = (id: T.Id, name: string) => call<T.ArtistAlias>('add_artist_alias', { id, name })
  deleteArtist = (id: T.Id) => call<void>('delete_artist', { id })
  duplicateArtistGroups = () => call<T.DuplicateArtistGroup[]>('duplicate_artist_groups')
  mergeArtists = (request: T.MergeArtistsRequest) =>
    call<T.MergeArtistsReport>('merge_artists', { request })
  enrichArtist = (id: T.Id, request: T.EnrichArtistRequest) =>
    call<T.EnrichArtistReport>('enrich_artist', { id, request })
  listReleaseGroups = (artist?: T.Id) => call<T.ReleaseGroup[]>('list_release_groups', { artist })
  getReleaseGroup = (id: T.Id) => call<T.ReleaseGroupDetails>('get_release_group', { id })
  createReleaseGroup = (input: T.ReleaseGroupInput) =>
    call<T.ReleaseGroup>('create_release_group', { input })
  deleteReleaseGroup = (id: T.Id) => call<void>('delete_release_group', { id })
  listReleases = (filter: T.ReleaseFilter = {}) => call<T.Release[]>('list_releases', { filter })
  getRelease = (id: T.Id) => call<T.ReleaseDetails>('get_release', { id })
  createRelease = (input: T.ReleaseInput) => call<T.Release>('create_release', { input })
  deleteRelease = (id: T.Id) => call<void>('delete_release', { id })
  listAlbums = () => call<T.AlbumSummary[]>('list_albums')
  updateReleaseGroup = (id: T.Id, patch: T.ReleaseGroupPatch) =>
    call<T.ReleaseGroup>('update_release_group', { id, patch })
  setAlbumComposers = (id: T.Id, composerIds: T.Id[]) =>
    call<T.Composer[]>('set_album_composers', { id, composerIds })
  addAlbumContributor = (id: T.Id, artistId: T.Id) =>
    call<T.Artist[]>('add_album_contributor', { id, artistId })
  removeAlbumContributor = (id: T.Id, artistId: T.Id) =>
    call<T.Artist[]>('remove_album_contributor', { id, artistId })
  listComposers = () => call<T.ComposerSummary[]>('list_composers')
  getComposer = (id: T.Id) => call<T.ComposerDetails>('get_composer', { id })
  createComposer = (input: T.ComposerInput) => call<T.Composer>('create_composer', { input })
  updateComposer = (id: T.Id, patch: Partial<T.ComposerInput>) =>
    call<T.Composer>('update_composer', { id, patch })
  deleteComposer = (id: T.Id) => call<void>('delete_composer', { id })

  listPlaylists = () => call<T.PlaylistSummary[]>('list_playlists')
  getPlaylist = (id: T.Id) => call<T.PlaylistDetails>('get_playlist', { id })
  createPlaylist = (input: T.PlaylistInput) => call<T.PlaylistDetails>('create_playlist', { input })
  updatePlaylist = (id: T.Id, patch: T.PlaylistPatch) =>
    call<T.Playlist>('update_playlist', { id, patch })
  deletePlaylist = (id: T.Id) => call<void>('delete_playlist', { id })
  duplicatePlaylist = (id: T.Id, name?: string) =>
    call<T.PlaylistDetails>('duplicate_playlist', { id, name })
  addToPlaylist = (id: T.Id, recordingIds: T.Id[]) =>
    call<T.PlaylistDetails>('add_to_playlist', { id, recordingIds })
  addReleaseToPlaylist = (id: T.Id, releaseId: T.Id) =>
    call<T.PlaylistDetails>('add_release_to_playlist', { id, releaseId })
  removePlaylistItem = (id: T.Id, itemId: T.Id) =>
    call<T.PlaylistDetails>('remove_playlist_item', { id, itemId })
  reorderPlaylistItem = (id: T.Id, itemId: T.Id, newIndex: number) =>
    call<T.PlaylistDetails>('reorder_playlist_item', { id, itemId, newIndex })

  listQueues = () => call<T.QueueSummary[]>('list_queues')
  activeQueue = () => call<T.QueueDetails | null>('active_queue')
  getQueue = (id: T.Id) => call<T.QueueDetails>('get_queue', { id })
  startQueue = (request: T.StartQueueRequest) => call<T.QueueDetails>('start_queue', { request })
  enqueue = (recordingIds: T.Id[], next: boolean) =>
    call<T.QueueDetails>('enqueue', { recordingIds, next })
  resumeQueue = (id: T.Id) => call<T.QueueDetails>('resume_queue', { id })
  removeQueueItem = (id: T.Id, itemId: T.Id) =>
    call<T.QueueDetails>('remove_queue_item', { id, itemId })
  reorderQueueItem = (id: T.Id, itemId: T.Id, newIndex: number) =>
    call<T.QueueDetails>('reorder_queue_item', { id, itemId, newIndex })
  shuffleQueue = (id: T.Id) => call<T.QueueDetails>('shuffle_queue', { id })
  setQueueLoop = (id: T.Id, mode: T.LoopMode) =>
    call<T.QueueDetails>('set_queue_loop', { id, mode })
  setActiveQueueItem = (id: T.Id, itemId: T.Id) =>
    call<T.QueueDetails>('set_active_queue_item', { id, itemId })
  nextQueueItem = (id: T.Id, step: T.QueueStep) =>
    call<T.ListItem | null>('next_queue_item', { id, step })
  previousQueueItem = (id: T.Id, step: T.QueueStep) =>
    call<T.ListItem | null>('previous_queue_item', { id, step })
  syncQueueToPlaylist = (id: T.Id, playlistId: T.Id) =>
    call<T.QueueDetails>('sync_queue_to_playlist', { id, playlistId })
  saveQueueAsPlaylist = (id: T.Id, name: string) =>
    call<T.PlaylistDetails>('save_queue_as_playlist', { id, name })
  deleteQueue = (id: T.Id) => call<void>('delete_queue', { id })

  editionCandidates = (id: T.Id) => call<T.EditionCandidatesReport>('edition_candidates', { id })
  previewVirtualEdition = (id: T.Id, provider: string, externalId: string) =>
    call<T.VirtualEditionPreview>('preview_virtual_edition', { id, provider, externalId })
  createVirtualEdition = (id: T.Id, request: T.CreateVirtualEditionRequest) =>
    call<T.ReleaseDetails>('create_virtual_edition', { id, request })
  listRecordings = () => call<T.Recording[]>('list_recordings')
  getRecording = (id: T.Id) => call<T.RecordingDetails>('get_recording', { id })
  createRecording = (input: T.RecordingInput) => call<T.Recording>('create_recording', { input })
  deleteRecording = (id: T.Id) => call<void>('delete_recording', { id })
  listTracks = (release?: T.Id) => call<T.Track[]>('list_tracks', { release })
  createTrack = (input: T.TrackInput) => call<T.Track>('create_track', { input })
  deleteTrack = (id: T.Id) => call<void>('delete_track', { id })

  catalogProviders = () => call<T.CatalogProvider[]>('catalog_providers')
  catalogSearch = (query: T.CatalogQuery) =>
    call<T.CatalogSearchReport>('catalog_search', { query })
  catalogImport = (releaseRef: string) => call<T.ImportedRelease>('catalog_import', { releaseRef })
  searchCatalogArtists = (query: string, provider?: string, limit?: number) =>
    call<T.CatalogArtistSearchReport>('search_catalog_artists', {
      query: { query, provider, limit },
    })
  lookupCatalogArtist = (provider: string, externalId: string) =>
    call<T.CatalogArtistDetails>('lookup_catalog_artist', { provider, externalId })

  streamUrl = (): string => {
    throw new ApiClientError(404, 'not_found', 'The desktop app plays files by itself.')
  }
  playbackPlay = (assetId: T.Id) => call<T.PlaybackSnapshot>('playback_play', { assetId })
  playbackPlayRecording = (recordingId: T.Id) =>
    call<T.PlaybackSnapshot>('playback_play_recording', { recordingId })
  playbackPlayQueueItem = (queueId: T.Id, itemId: T.Id) =>
    call<T.PlaybackSnapshot>('playback_play_queue_item', { queueId, itemId })
  playbackNext = () => call<T.PlaybackSnapshot>('playback_next')
  playbackPrevious = () => call<T.PlaybackSnapshot>('playback_previous')
  playbackPause = () => call<T.PlaybackSnapshot>('playback_pause')
  playbackResume = () => call<T.PlaybackSnapshot>('playback_resume')
  playbackStop = () => call<T.PlaybackSnapshot>('playback_stop')
  playbackSeek = (positionMs: number) => call<T.PlaybackSnapshot>('playback_seek', { positionMs })
  playbackSetVolume = (volume: number) =>
    call<T.PlaybackSnapshot>('playback_set_volume', { volume })
  playbackSetMuted = (muted: boolean) => call<T.PlaybackSnapshot>('playback_set_muted', { muted })
  playbackState = () => call<T.PlaybackSnapshot>('playback_state')

  listTasks = () => call<T.TaskInfo[]>('list_tasks')
  cancelTask = (id: number) => call<boolean>('cancel_task', { id })
  clearFinishedTasks = () => call<number>('clear_finished_tasks')

  listInbox = (status?: T.InboxStatus) => call<T.InboxEntry[]>('list_inbox', { status })
  createInboxItem = (kind: T.InboxKind, content: string) =>
    call<T.InboxEntry>('create_inbox_item', { kind, content })
  resolveInboxItem = (id: T.Id, targetId: T.Id) =>
    call<T.InboxEntry>('resolve_inbox_item', { id, targetId })
  failInboxItem = (id: T.Id) => call<T.InboxEntry>('fail_inbox_item', { id })
  reopenInboxItem = (id: T.Id) => call<T.InboxEntry>('reopen_inbox_item', { id })
  deleteInboxItem = (id: T.Id) => call<void>('delete_inbox_item', { id })

  storageStatus = () => call<T.StorageStatus[]>('storage_status')
  storageScan = (request: T.ScanRequest = {}) => call<T.ScanReport>('storage_scan', { request })
  storageOrganize = (request: T.OrganizeRequest) =>
    call<T.OrganizeReport>('storage_organize', { request })
  mirrorStatus = () => call<T.MirrorStatus>('mirror_status')
  mirrorNow = (volume?: string) => call<T.MirrorReport>('mirror_now', { volume })
  findDanglingFiles = (volume?: string) =>
    call<T.DanglingFilesReport>('find_dangling_files', { volume })
  deleteDanglingFiles = (files: T.DanglingFileRef[]) =>
    call<T.DeleteDanglingReport>('delete_dangling_files', { files })
  importDirectory = (request: T.ImportRequest) =>
    call<T.ImportReport>('import_directory', { request })
  listFiles = (filter: T.FileFilter = {}) => call<T.FileSummary[]>('list_files', { filter })
  getFile = (id: T.Id) => call<T.FileDetails>('get_file', { id })
  pinFile = (id: T.Id, fetch = true) => call<T.FileDetails>('pin_file', { id, fetch })
  unpinFile = (id: T.Id) => call<T.FileDetails>('unpin_file', { id })
  cacheStats = () => call<T.CacheStatus>('cache_stats')
  cachePrune = (maxBytes?: number) => call<T.PruneReport>('cache_prune', { maxBytes })

  listDevices = () => call<T.DeviceList>('list_devices')
  createInvite = () => call<string>('create_invite')
  pairDevice = (ticket: string, replace = false) =>
    call<T.PairReport>('pair_device', { ticket, replace })
  unpairDevice = (id: string) => call<void>('unpair_device', { id })
  syncNow = (target?: string) => call<T.NetworkSyncReport>('sync_now', { target })

  githubStatus = () => call<T.GitHubStatus>('github_status')
  createGitHubIssue = (request: T.CreateGitHubIssueRequest) =>
    call<T.CreatedGitHubIssue>('create_github_issue', { request })

  checkForUpdate = () => call<T.UpdateInfo>('check_for_update')
  installUpdate = () => call<void>('install_update')

  getConfig = () => call<T.ConfigView>('get_config')
  patchConfig = (patch: T.ConfigPatch) => call<T.ConfigChange>('patch_config', { patch })

  pickFolder = () => open({ directory: true, multiple: false })
  openRemoteServer = (url: string) => call<void>('open_remote_server', { url })
}
