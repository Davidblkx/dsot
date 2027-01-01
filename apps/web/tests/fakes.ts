import { render } from '@testing-library/svelte'
import type { Component } from 'svelte'
import { vi, type Mock } from 'vitest'

import type {
  AlbumSummary,
  ArtistDetails,
  ArtistSummary,
  Capabilities,
  Config,
  Composer,
  DsotClient,
  Health,
  InboxEntry,
  ListItem,
  MirrorStatus,
  PlaylistDetails,
  QueueDetails,
  Release,
  ReleaseDetails,
  ReleaseGroup,
  StorageStatus,
  TaskInfo,
} from '../src/lib/client'
import Host from './Host.svelte'

type Fake = {
  [Name in keyof DsotClient]-?: DsotClient[Name] extends Capabilities ? Capabilities : Mock
}

const WEB: Capabilities = {
  mode: 'web',
  supportsAuth: true,
  canPickNativeFolder: false,
  canOpenRemoteServer: false,
  supportsUpdates: false,
}

/** A client with these answers. Everything else fails if it is used. */
export function fakeClient(
  answers: Record<string, unknown> = {},
  capabilities: Partial<Capabilities> = {},
): Fake {
  const all: Record<string, unknown> = {
    listInbox: [],
    listTasks: [],
    mirrorStatus: mirrorStatus(),
    activeQueue: null,
    ...answers,
  }
  const methods = new Map<string, unknown>([
    ['capabilities', { ...WEB, ...capabilities }],
    ['streamUrl', vi.fn((id: string) => `/stream/${id}`)],
  ])
  return new Proxy({} as Fake, {
    get(_, name) {
      if (typeof name !== 'string' || name === 'then') return undefined
      if (!methods.has(name)) {
        const answer = all[name]
        const method = vi.fn(async (...args: unknown[]) => {
          if (!(name in all)) throw new Error(`unexpected call of ${name}`)
          return typeof answer === 'function' ? answer(...args) : answer
        })
        methods.set(name, method)
      }
      return methods.get(name)
    },
  })
}

export function show(client: DsotClient, view: unknown, props: Record<string, unknown> = {}) {
  return render(Host, {
    props: { client, view: view as Component<Record<string, unknown>>, props },
  })
}

export const health = (changes: Partial<Health> = {}): Health => ({
  status: 'ok',
  mode: 'web',
  core_version: '0.1.0',
  device_name: 'nas',
  auth_required: true,
  setup_required: false,
  authenticated: true,
  ...changes,
})

export const artist = (
  id: string,
  name: string,
  changes: Partial<ArtistSummary> = {},
): ArtistSummary => ({
  id,
  name,
  mbid: null,
  sort_name: null,
  disambiguation: null,
  release_count: 0,
  ...changes,
})

export const task = (changes: Partial<TaskInfo> = {}): TaskInfo => ({
  id: 1,
  kind: 'scan',
  title: 'Scan all storages',
  status: 'running',
  completed: 0,
  total: null,
  unit: 'files',
  detail: null,
  bytes_transferred: null,
  cancellable: true,
  started_at_ms: Date.now(),
  finished_at_ms: null,
  error: null,
  ...changes,
})

export const discography = (
  changes: Partial<ArtistDetails['discography']> = {},
): ArtistDetails['discography'] => ({
  albums: [],
  live_albums: [],
  eps_and_singles: [],
  compilations_and_soundtracks: [],
  appears_on: [],
  ...changes,
})

export const composer = (id: string, name: string, changes: Partial<Composer> = {}): Composer => ({
  id,
  name,
  mbid: null,
  sort_name: null,
  disambiguation: null,
  ...changes,
})

export const group = (
  id: string,
  title: string,
  changes: Partial<ReleaseGroup> = {},
): ReleaseGroup => ({
  id,
  title,
  mbid: null,
  artist_id: 'a1',
  primary_type: 'album',
  first_release_year: null,
  default_release_id: null,
  ...changes,
})

/** An album with a single release, which has the id `r-<id>`. */
export const album = (
  id: string,
  title: string,
  changes: Partial<AlbumSummary> = {},
): AlbumSummary => ({
  ...group(id, title),
  artist_name: 'Low',
  release_count: 1,
  effective_release_id: `r-${id}`,
  effective_year: null,
  composers: [],
  ...changes,
})

export const releaseDetails = (
  of: Release,
  changes: Partial<ReleaseDetails> = {},
): ReleaseDetails => ({
  ...of,
  release_group: group(of.release_group_id, of.title),
  artist: artist('a1', 'Low'),
  external_ids: [],
  tracks: [],
  editions: [of],
  derived_from: null,
  composers: [],
  contributors: [],
  ...changes,
})

export const release = (id: string, title: string, changes: Partial<Release> = {}): Release => ({
  id,
  title,
  mbid: null,
  release_group_id: 'g1',
  barcode: null,
  release_date: '2002-09-24',
  format: 'CD',
  label: null,
  country: null,
  derived_from_release_id: null,
  ...changes,
})

/** The ids of its recording and file are `c-<id>` and `f-<id>`. */
export const listItem = (id: string, title: string, changes: Partial<ListItem> = {}): ListItem => ({
  id,
  title,
  recording_id: `c-${id}`,
  artist: 'Low',
  release_id: 'r1',
  release_title: 'Trust',
  duration_ms: 60_000,
  playable_asset_id: `f-${id}`,
  ...changes,
})

export const queue = (
  id: string,
  items: ListItem[],
  changes: Partial<QueueDetails> = {},
): QueueDetails => ({
  id,
  name: 'Trust',
  device_id: 'd1',
  device_name: 'nas',
  created_at_ms: 1,
  updated_at_ms: 1,
  live: true,
  active_item_id: items[0]?.id ?? null,
  loop_mode: 'off',
  source_playlist_id: null,
  is_active_here: true,
  items,
  ...changes,
})

export const playlist = (
  id: string,
  name: string,
  items: ListItem[] = [],
  changes: Partial<PlaylistDetails> = {},
): PlaylistDetails => ({
  id,
  name,
  description: null,
  created_at_ms: 1,
  updated_at_ms: 1,
  items,
  ...changes,
})

export const inboxEntry = (changes: Partial<InboxEntry> = {}): InboxEntry => ({
  id: 'i1',
  kind: 'note',
  content: 'Buy tickets',
  status: 'pending',
  resolved_id: null,
  album: null,
  ...changes,
})

export const mirrorStatus = (changes: Partial<MirrorStatus> = {}): MirrorStatus => ({
  enabled_volumes: [],
  active: false,
  current_volume: null,
  completed: 0,
  pending: 0,
  failed_peers: [],
  errors: [],
  bytes_transferred: 0,
  last_run_ms: null,
  ...changes,
})

export const storage = (changes: Partial<StorageStatus> = {}): StorageStatus => ({
  name: 'default',
  kind: 'local',
  priority: 10,
  mode: 'managed',
  no_metadata: false,
  location: '/music',
  health: { status: 'available' },
  file_count: 3,
  auto_mirror: false,
  mirror_pending: null,
  ...changes,
})

export const config = (): Config => ({
  data_dir: '/data',
  device: { name: 'nas' },
  log: { level: 'info', file: '/var/log/dsot.log' },
  network: {
    enabled: true,
    lazy: false,
    headless: false,
    relay_enabled: true,
    relay_urls: [],
    peer_priority: 50,
    auto_sync_on_start: true,
    auto_sync_interval_secs: 900,
    auto_sync_debounce_secs: 10,
  },
  musicbrainz: { contact: null, base_url: null },
  catalog: {
    providers: ['deezer', 'musicbrainz', 'discogs'],
    deezer: { enabled: true, base_url: null },
    discogs: { enabled: true, token: '***', base_url: null },
  },
  storage: {
    cache_max_bytes: 10 * 1024 ** 3,
    cache_priority: 20,
    mirror_max_concurrent: 1,
    mirror_max_bytes_per_sec: 0,
    local: {
      default: {
        path: '/music',
        priority: 10,
        mode: 'managed',
        layout: '{title}',
        advertise_to_peers: true,
        no_metadata: false,
        auto_mirror: false,
      },
    },
    s3: {
      cloud: {
        endpoint: 'https://s3.example.com',
        region: 'eu',
        bucket: 'music',
        prefix: null,
        priority: 100,
        mode: 'read_only',
        path_style: false,
        no_metadata: true,
        auto_mirror: false,
        access_key_id: '***',
        secret_access_key: '***',
      },
    },
  },
  http: {
    enabled: true,
    bind: '127.0.0.1:8080',
    auth_required: true,
    secure_cookies: false,
    web_dir: null,
    web_release_url: null,
  },
  github: { token: '***', repo: 'Davidblkx/dsot', default_labels: [], base_url: null },
  playback: { queue_prune_min_duration_secs: 1800, queue_prune_min_tracks: 4, queue_max_saved: 50 },
})
