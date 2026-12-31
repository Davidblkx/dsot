import { render } from '@testing-library/svelte'
import type { Component } from 'svelte'
import { vi, type Mock } from 'vitest'

import type {
  ArtistSummary,
  Capabilities,
  Config,
  DsotClient,
  Health,
  InboxEntry,
  MirrorStatus,
  Release,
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

export const release = (id: string, title: string): Release => ({
  id,
  title,
  mbid: null,
  release_group_id: 'g1',
  barcode: null,
  release_date: '2002-09-24',
  format: 'CD',
  label: null,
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
})
