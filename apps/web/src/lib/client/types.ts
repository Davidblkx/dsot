// The JSON of `/api/v1`, which are the types of `dsot-core`.

export type Id = string

export interface Artist {
  id: Id
  mbid: string | null
  name: string
  sort_name: string | null
  disambiguation: string | null
}

export interface ArtistSummary extends Artist {
  release_count: number
}

export interface ArtistAlias {
  id: Id
  artist_id: Id
  name: string
}

export interface ReleaseGroup {
  id: Id
  mbid: string | null
  artist_id: Id
  title: string
  primary_type: string
  /** When the music first came out. */
  first_release_year: number | null
  /** The release to open for this album. It may be gone by now. */
  default_release_id: Id | null
}

export interface Release {
  id: Id
  mbid: string | null
  release_group_id: Id
  title: string
  barcode: string | null
  release_date: string | null
  format: string | null
  label: string | null
  country: string | null
  /** Set for a virtual edition, which plays the files of this release. */
  derived_from_release_id: Id | null
}

export interface Composer {
  id: Id
  mbid: string | null
  name: string
  sort_name: string | null
  disambiguation: string | null
}

export interface ComposerSummary extends Composer {
  album_count: number
}

export interface ComposerDetails extends Composer {
  /** By year. */
  albums: AlbumSummary[]
}

export type ComposerInput = ArtistInput

/** An album in a list. */
export interface AlbumSummary extends ReleaseGroup {
  /** Empty if the artist was deleted. */
  artist_name: string
  release_count: number
  /** The release to open: the default one, or else the only one. */
  effective_release_id: Id | null
  /** The original year, or else that of the earliest release. */
  effective_year: number | null
  composers: Composer[]
}

/** The albums of an artist by kind, each of them by year. */
export interface ArtistDiscography {
  albums: AlbumSummary[]
  live_albums: AlbumSummary[]
  eps_and_singles: AlbumSummary[]
  compilations_and_soundtracks: AlbumSummary[]
  /** Albums of others. */
  appears_on: AlbumSummary[]
}

export interface Recording {
  id: Id
  mbid: string | null
  title: string
  duration_ms: number | null
  isrc: string | null
  artist_id: Id | null
}

export interface Track {
  id: Id
  mbid: string | null
  release_id: Id
  recording_id: Id
  disc_number: number
  position: number
  title: string
}

export interface ArtistDetails extends Artist {
  aliases: ArtistAlias[]
  release_groups: ReleaseGroup[]
  discography: ArtistDiscography
}

export interface ReleaseGroupDetails extends ReleaseGroup {
  artist: Artist | null
  /** Oldest first. */
  releases: Release[]
  effective_release_id: Id | null
  effective_year: number | null
  composers: Composer[]
  contributors: Artist[]
}

/** Fields left out stay as they are, and `null` removes a value. */
export interface ReleaseGroupPatch {
  title?: string
  primary_type?: string
  first_release_year?: number | null
  default_release_id?: Id | null
}

export interface TrackDetails extends Track {
  duration_ms: number | null
  /** Only if it is not the artist of the release. */
  artist: string | null
  /** The best file of it, if there is any. */
  playable_asset_id: Id | null
}

export interface ReleaseDetails extends Release {
  release_group: ReleaseGroup | null
  artist: Artist | null
  external_ids: { provider: string; external_id: string }[]
  tracks: TrackDetails[]
  /** All releases of the album with this one, oldest first. */
  editions: Release[]
  /** Whose files a virtual edition plays. `null` if it was deleted. */
  derived_from: Release | null
  composers: Composer[]
  contributors: Artist[]
}

/** A release of a catalog that may be another edition of an album. */
export interface EditionCandidate {
  provider: string
  external_id: string
  title: string
  artist: string | null
  release_date: string | null
  track_count: number | null
  country: string | null
  format: string | null
  label: string | null
  /** It cannot be added again. */
  in_library: boolean
}

export interface EditionCandidatesReport {
  /** Oldest first. */
  candidates: EditionCandidate[]
  /** Catalogs that did not answer. */
  problems: ProviderProblem[]
}

export interface CatalogTrack {
  disc_number: number
  position: number
  title: string
  recording: { title: string; duration_ms: number | null }
}

export interface CatalogRelease {
  external_id: string
  mbid: string | null
  title: string
  release_date: string | null
  barcode: string | null
  format: string | null
  label: string | null
  country: string | null
  tracks: CatalogTrack[]
}

export type MatchConfidence = 'exact' | 'likely' | 'unmatched'

/** A track of an edition with the recording to play for it. */
export interface TrackMatchSuggestion {
  catalog_track: CatalogTrack
  suggested_recording_id: Id | null
  confidence: MatchConfidence
}

/** What a virtual edition would look like. */
export interface VirtualEditionPreview {
  provider: string
  catalog_release: CatalogRelease
  /** What there is to choose from. */
  source_tracks: TrackDetails[]
  /** One for each track of the catalog. */
  matches: TrackMatchSuggestion[]
}

export interface VirtualTrackInput {
  disc_number: number
  position: number
  title: string
  /** Without one, the track is listed but cannot be played. */
  recording_id: Id | null
  duration_ms: number | null
}

export interface CreateVirtualEditionRequest {
  title: string
  release_date: string | null
  country: string | null
  format: string | null
  label: string | null
  barcode: string | null
  mbid: string | null
  provider: string
  external_id: string
  tracks: VirtualTrackInput[]
  set_as_default: boolean
}

export interface RecordingDetails extends Recording {
  artist: Artist | null
  releases: Release[]
  /** The best file of it, if there is any. */
  playable_asset_id: Id | null
}

export interface ArtistInput {
  name: string
  sort_name?: string
  disambiguation?: string
  mbid?: string
}

export interface ReleaseGroupInput {
  artist_id: Id
  title: string
  primary_type?: string
}

export interface ReleaseInput {
  release_group_id: Id
  title: string
  release_date?: string
  format?: string
  label?: string
  barcode?: string
}

export interface RecordingInput {
  title: string
  artist_id?: Id
  duration_ms?: number
}

export interface TrackInput {
  release_id: Id
  recording_id: Id
  position: number
  disc_number?: number
  title?: string
}

export interface ReleaseFilter {
  release_group?: Id
  artist?: Id
}

export interface SearchResults {
  artists: Artist[]
  composers: Composer[]
  release_groups: ReleaseGroup[]
  releases: Release[]
  recordings: Recording[]
  tracks: Track[]
  inbox_items: InboxItem[]
  playlists: Playlist[]
  /** Recordings among these, or on these tracks, that have a file. */
  playable_recordings: Id[]
}

export type PlaybackStatus = 'idle' | 'fetching' | 'playing' | 'paused' | 'stopped' | 'error'

/** What the player shows. The desktop app knows more, but nobody needs it. */
export interface PlaybackTrack {
  asset_id: Id
  recording_id: Id | null
  title: string
  artist: string | null
  release_id: Id | null
  release_title: string | null
  duration_ms: number | null
}

export interface PlaybackSnapshot {
  status: PlaybackStatus
  /** Stays after the end, so that it can be played again. */
  track: PlaybackTrack | null
  position_ms: number
  duration_ms: number | null
  /** From 0 to 1. Keeps its value while muted. */
  volume: number
  muted: boolean
  error: string | null
  /** Where the track is from. Missing if it is not from a queue. */
  queue_id?: Id | null
  queue_item_id?: Id | null
  /** The desktop app may play another track, even if this one stopped. */
  continues?: boolean
}

export interface Playlist {
  id: Id
  name: string
  description: string | null
  created_at_ms: number
  updated_at_ms: number
}

export interface PlaylistSummary extends Playlist {
  track_count: number
  total_duration_ms: number
}

/** A recording in a playlist or queue, which can have it several times. */
export interface ListItem {
  id: Id
  recording_id: Id
  title: string
  artist: string | null
  release_id: Id | null
  release_title: string | null
  duration_ms: number | null
  /** The best file of it. */
  playable_asset_id: Id | null
}

export interface PlaylistDetails extends Playlist {
  items: ListItem[]
}

export interface PlaylistInput {
  name: string
  description?: string
  recording_ids?: Id[]
}

/** An empty description removes it. */
export interface PlaylistPatch {
  name?: string
  description?: string
}

/** What comes after the last item, or with `track` after each one. */
export type LoopMode = 'off' | 'queue' | 'track'

/** What a device plays, or played. */
export interface Queue {
  id: Id
  name: string | null
  device_id: string
  device_name: string
  created_at_ms: number
  updated_at_ms: number
  /** Whether a device is using it. */
  live: boolean
  active_item_id: Id | null
  loop_mode: LoopMode
  source_playlist_id: Id | null
  /** Used by this device, or by the server of this page. */
  is_active_here: boolean
}

export interface QueueSummary extends Queue {
  track_count: number
  total_duration_ms: number
  active_track_title: string | null
}

export interface QueueDetails extends Queue {
  items: ListItem[]
}

/** What to play: one of the first four. */
export interface StartQueueRequest {
  recordings?: Id[]
  release_id?: Id
  album_id?: Id
  playlist_id?: Id
  /** Where to start. By default with the first one that has a file. */
  start_recording_id?: Id
  start_index?: number
  name?: string
}

export interface QueueStep {
  /** The item that was played. */
  from?: Id | null
  /** It was played to its end, so it may be repeated. */
  ended?: boolean
}

export interface CatalogProvider {
  name: string
  enabled: boolean
  available: boolean
  reason: string | null
}

export interface CatalogQuery {
  q: string
  artist?: string
  provider?: string
  limit?: number
}

export interface CatalogHit {
  provider: string
  external_id: string
  title: string
  artist: string | null
  release_date: string | null
  track_count: number | null
}

interface ProviderProblem {
  provider: string
  message: string
}

export interface CatalogSearchReport {
  results: CatalogHit[]
  problems: ProviderProblem[]
}

/** Artists that may be the same, the most likely primary one first. */
export interface DuplicateArtistGroup {
  key: string
  artists: ArtistSummary[]
}

export interface MergeArtistsRequest {
  /** The artist that stays. */
  target_id: Id
  source_ids: Id[]
}

export interface MergeArtistsReport {
  target: Artist
  merged_count: number
  aliases_added: number
  release_groups_moved: number
  recordings_moved: number
  external_ids_moved: number
  contributions_moved: number
}

export interface CatalogArtistSummary {
  provider: string
  external_id: string
  mbid: string | null
  name: string
  sort_name: string | null
  disambiguation: string | null
}

export interface CatalogArtistDetails extends CatalogArtistSummary {
  aliases: string[]
}

export interface CatalogArtistSearchReport {
  results: CatalogArtistSummary[]
  /** Catalogs that did not answer. */
  errors: ProviderProblem[]
}

/** Fields left out stay as they are. */
export interface EnrichArtistRequest {
  name?: string
  sort_name?: string
  disambiguation?: string
  mbid?: string
  add_aliases?: string[]
  external_id?: { provider: string; external_id: string }
}

export interface EnrichArtistReport {
  artist: Artist
  aliases_added: number
  external_id_added: boolean
}

export type TaskKind = 'sync' | 'scan' | 'mirror' | 'import' | 'organize'
export type TaskStatus = 'running' | 'completed' | 'failed' | 'cancelled'

/** Long work that is running, or finished recently. */
export interface TaskInfo {
  id: number
  kind: TaskKind
  title: string
  status: TaskStatus
  completed: number
  /** `null` if not known (yet). */
  total: number | null
  /** What is counted, such as "files". */
  unit: string
  detail: string | null
  bytes_transferred: number | null
  /** `false` once it is finished, or about to stop. */
  cancellable: boolean
  started_at_ms: number
  finished_at_ms: number | null
  error: string | null
}

export interface ImportedRelease {
  provider: string
  external_id: string
  artist: Artist
  release_group: ReleaseGroup
  release: Release
  track_count: number
}

export type InboxStatus = 'pending' | 'resolved' | 'failed'
export type InboxKind = 'artist' | 'release' | 'track' | 'link' | 'file' | 'note'

export interface InboxItem {
  id: Id
  kind: InboxKind
  content: string
  status: InboxStatus
  resolved_id: Id | null
}

export interface InboxEntry extends InboxItem {
  album: { title: string; source_dir: string; is_here: boolean; suggestions: string[] } | null
}

export type StorageMode = 'read_only' | 'managed'

export interface StorageStatus {
  name: string
  kind: 'local' | 's3' | 'cache' | 'peers'
  priority: number
  mode: StorageMode
  no_metadata: boolean
  location: string | null
  health: { status: 'available' } | { status: 'unavailable'; reason: string }
  file_count: number | null
  /** Whether it gets a copy of every file. */
  auto_mirror: boolean
  /** Files it does not have yet, if it does. */
  mirror_pending: number | null
}

export interface PathProblem {
  path: string
  error: string
}

export interface ItemProblem {
  item: string
  reason: string
}

export interface ScanRequest {
  volumes?: string[]
  force_prune?: boolean
}

export interface ScanReport {
  volumes_scanned: string[]
  volumes_skipped: { volume: string; reason: string }[]
  scanned: number
  unchanged: number
  added: number
  updated: number
  pruned: number
  inbox_queued: number
  errors: PathProblem[]
  /** Ended early, because it was cancelled. */
  stopped?: boolean
}

export interface MirrorStatus {
  /** Storages with `auto_mirror`. */
  enabled_volumes: string[]
  active: boolean
  current_volume: string | null
  /** Files copied by the current run, or by the last one that copied any. */
  completed: number
  /** Files that the enabled storages lack in total. */
  pending: number
  /** Names of devices that did not respond. */
  failed_peers: string[]
  errors: ItemProblem[]
  bytes_transferred: number
  last_run_ms: number | null
}

export interface MirrorReport {
  volumes: string[]
  completed: number
  /** Files that nothing could provide right now. */
  skipped: number
  bytes_transferred: number
  failed_peers: string[]
  errors: ItemProblem[]
  /** Ended early, because the network or the settings changed. */
  stopped: boolean
}

export interface DanglingFileRef {
  volume: string
  relative_path: string
}

export interface DanglingFile extends DanglingFileRef {
  size_bytes: number
}

export interface DanglingFilesReport {
  files: DanglingFile[]
  total_bytes: number
  volumes_skipped: { volume: string; reason: string }[]
}

export interface DeleteDanglingReport {
  deleted_count: number
  freed_bytes: number
  /** Files that were left alone, with the reason. */
  skipped: string[]
}

export interface OrganizeRequest {
  volume: string
  dry_run: boolean
  write_tags?: boolean
}

export interface OrganizeReport {
  moved: number
  unchanged: number
  removed_dirs: number
  planned: { asset_id: Id; from: string; to: string }[]
  errors: ItemProblem[]
  /** Ended early, because it was cancelled. */
  stopped?: boolean
  tags: { updated: number; unchanged: number; errors: ItemProblem[] } | null
}

export interface ImportRequest {
  path: string
  volume?: string
  provider?: string
  release_id?: string
  dry_run?: boolean
  write_tags?: boolean
  as_is?: boolean
  move_files?: boolean
}

export interface ImportReport {
  target_volume: string
  /** Ended early, because it was cancelled. */
  stopped?: boolean
  dry_run: boolean
  imported: {
    source_dir: string
    title: string
    artist: string | null
    provider: string | null
    external_id: string | null
    release_id: Id | null
    files: {
      from: string
      to: string
      status: 'copied' | 'already_present' | 'planned'
      source_removed: boolean
    }[]
    errors: PathProblem[]
  }[]
  inbox: { source_dir: string; album: string; track_count: number; reason: string }[]
  errors: PathProblem[]
}

export interface FileFilter {
  volume?: string
  recording_id?: Id
}

export interface AudioAsset {
  id: Id
  blake3: string
  recording_id: Id | null
  codec: string
  bitrate_kbps: number | null
  sample_rate_hz: number | null
  channels: number | null
  duration_ms: number | null
  byte_size: number
}

export interface FileSummary extends AudioAsset {
  title: string | null
  volumes: string[]
  pinned: boolean
}

export interface FileDetails {
  asset: AudioAsset
  title: string | null
  pinned: boolean
  local_files: { volume_name: string; rel_path: string; path: string | null }[]
  locations: { backend_kind: string; backend_ref: string; locator: string }[]
}

export interface CacheStatus {
  files: number
  bytes: number
  pinned_files: number
  pinned_bytes: number
  max_bytes: number
}

export interface PruneReport {
  evicted: number
  freed_bytes: number
  remaining_bytes: number
  errors: string[]
}

export interface PairedDevice {
  id: Id
  endpoint_id: string
  name: string
  last_seen_ms: number | null
}

export interface DeviceList {
  this: {
    name: string
    endpoint_id: string
    library_id: string
    online: boolean
    addresses: string[]
  }
  paired: PairedDevice[]
}

export interface SyncOutcome {
  device: PairedDevice
  stats: { cells_sent: number; cells_received: number; rounds: number } | null
  error: string | null
}

export interface NetworkSyncReport {
  peers_synced: number
  /** Offline, or failed for another reason. */
  peers_unreachable: number
  cells_sent: number
  cells_received: number
  outcomes: SyncOutcome[]
  /** Ended early, because it was cancelled. */
  stopped?: boolean
}

/** What is lost if the library on this device is replaced. */
export interface LocalDataSummary {
  artists: number
  release_groups: number
  releases: number
  recordings: number
  inbox_items: number
  paired_devices: number
}

export interface PairReport {
  device: PairedDevice
  sync: SyncOutcome
}

export interface LocalVolumeConfig {
  path: string
  priority: number
  mode: StorageMode
  layout: string
  advertise_to_peers: boolean
  no_metadata: boolean
  auto_mirror: boolean
}

export interface S3BackendConfig {
  endpoint: string | null
  region: string
  bucket: string
  prefix: string | null
  priority: number
  mode: StorageMode
  path_style: boolean
  no_metadata: boolean
  auto_mirror: boolean
  access_key_id: string | null
  secret_access_key: string | null
}

export interface GitHubStatus {
  /** There is a token. */
  configured: boolean
  repo: string
  log_file_available: boolean
}

export type GitHubIssueKind = 'none' | 'bug' | 'enhancement'

export interface CreateGitHubIssueRequest {
  title: string
  description: string
  kind: GitHubIssueKind
  context: { platform: string; screen: string; viewport?: string; client_info?: string }
  attach_logs: boolean
}

export interface CreatedGitHubIssue {
  number: number
  html_url: string
}

export interface UpdateInfo {
  available: boolean
  current_version: string
  version: string | null
  notes: string | null
  pub_date: string | null
  /** If not, the user has to download it from `release_url`. */
  can_install_in_place: boolean
  release_url: string | null
}

export type LogLevel = 'trace' | 'debug' | 'info' | 'warn' | 'error'

/** Secrets are `***` if they are set. */
export interface Config {
  data_dir: string
  device: { name: string }
  log: { level: LogLevel; file: string | null }
  network: {
    enabled: boolean
    lazy: boolean
    headless: boolean
    relay_enabled: boolean
    relay_urls: string[]
    peer_priority: number
    auto_sync_on_start: boolean
    /** 0 to never sync regularly. */
    auto_sync_interval_secs: number
    /** 0 to not sync after changes. */
    auto_sync_debounce_secs: number
  }
  musicbrainz: { contact: string | null; base_url: string | null }
  catalog: {
    providers: string[]
    deezer: { enabled: boolean; base_url: string | null }
    discogs: { enabled: boolean; token: string | null; base_url: string | null }
  }
  storage: {
    cache_max_bytes: number
    cache_priority: number
    mirror_max_concurrent: number
    /** 0 for no limit. */
    mirror_max_bytes_per_sec: number
    local: Record<string, LocalVolumeConfig>
    s3: Record<string, S3BackendConfig>
  }
  http: {
    enabled: boolean
    bind: string
    auth_required: boolean
    secure_cookies: boolean
    web_dir: string | null
    web_release_url: string | null
  }
  github: {
    token: string | null
    repo: string
    default_labels: string[]
    base_url: string | null
  }
  playback: {
    queue_prune_min_duration_secs: number
    queue_prune_min_tracks: number
    queue_max_saved: number
  }
}

/** Only what changes. `null` removes a setting. */
export type ConfigPatch = {
  [Section in Exclude<keyof Config, 'data_dir' | 'storage'>]?: Record<string, unknown>
} & {
  data_dir?: string
  storage?: {
    cache_max_bytes?: number
    cache_priority?: number
    mirror_max_concurrent?: number
    mirror_max_bytes_per_sec?: number
    local?: Record<string, Record<string, unknown>>
    s3?: Record<string, Record<string, unknown>>
    remove_local?: string[]
    remove_s3?: string[]
  }
}

export type ConfigWarning =
  { kind: 'invalid_value'; key: string; reason: string } | { kind: 'unknown_key'; key: string }

export interface ConfigView {
  config: Config
  warnings: ConfigWarning[]
  /** Settings like `github.repo` that all devices share at the moment. */
  synced_keys: string[]
  /** Settings that could be shared, but have an environment variable here. */
  env_overridden_keys: string[]
  /** Where the settings that are not shared are kept. */
  config_path: string | null
}

export interface ConfigChange extends ConfigView {
  restart_required: boolean
}

export interface Health {
  status: string
  mode: 'web' | 'desktop'
  cli_version?: string
  core_version: string
  device_name: string
  auth_required: boolean
  setup_required: boolean
  authenticated: boolean
}

export interface ApiToken {
  id: string
  name: string
  created_at_ms: number
  last_used_ms: number | null
}

export interface NewApiToken {
  id: string
  name: string
  created_at_ms: number
  /** Cannot be shown again. */
  token: string
}
