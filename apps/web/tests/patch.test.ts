import { expect, test } from 'vitest'

import type { Config } from '../src/lib/client'
import { configPatch, isEmpty } from '../src/lib/config/patch'
import { config } from './fakes'

function patchAfter(edit: (config: Config) => void) {
  const after = config()
  edit(after)
  return configPatch(config(), after)
}

test('nothing is sent if nothing changed', () => {
  expect(patchAfter(() => {})).toEqual({})
  expect(isEmpty(patchAfter(() => {}))).toBe(true)
  // Empty text is the same as a setting that is missing.
  expect(patchAfter((c) => (c.musicbrainz.contact = ''))).toEqual({})
})

test('only changed settings are sent', () => {
  const patch = patchAfter((c) => {
    c.device.name = 'attic'
    c.network.relay_urls = ['https://relay.example.com']
    c.catalog.providers = ['musicbrainz', 'deezer']
    c.storage.cache_max_bytes = 5
    c.storage.local['default']!.priority = 1
  })
  expect(patch).toEqual({
    device: { name: 'attic' },
    network: { relay_urls: ['https://relay.example.com'] },
    catalog: { providers: ['musicbrainz', 'deezer'] },
    storage: { cache_max_bytes: 5, local: { default: { priority: 1 } } },
  })
})

test('hidden secrets are never sent', () => {
  for (const placeholder of ['***', '[REDACTED]']) {
    const patch = patchAfter((c) => {
      c.catalog.discogs.token = placeholder
      c.github.token = placeholder
      c.storage.s3['cloud']!.secret_access_key = placeholder
      c.storage.s3['cloud']!.region = 'us'
      c.storage.s3['copy'] = { ...c.storage.s3['cloud']!, access_key_id: placeholder }
    })
    expect(JSON.stringify(patch)).not.toContain(placeholder)
    expect(patch.storage?.s3?.['cloud']).toEqual({ region: 'us' })
  }
  const patch = patchAfter((c) => {
    c.catalog.discogs.token = 'new'
    c.storage.s3['cloud']!.access_key_id = 'id'
  })
  expect(patch).toEqual({
    catalog: { discogs: { token: 'new' } },
    storage: { s3: { cloud: { access_key_id: 'id' } } },
  })
})

test('emptied settings are removed, unless they are required', () => {
  const patch = patchAfter((c) => {
    c.log.file = ' '
    c.catalog.discogs.token = null
    c.storage.s3['cloud']!.endpoint = ''
    c.device.name = ''
  })
  expect(patch).toEqual({
    log: { file: null },
    catalog: { discogs: { token: null } },
    storage: { s3: { cloud: { endpoint: null } } },
    device: { name: '' }, // the server explains what is wrong with that
  })
})

test('automatic syncs are configured', () => {
  const patch = patchAfter((c) => {
    c.network.auto_sync_on_start = false
    c.network.auto_sync_interval_secs = 0
    c.network.auto_sync_debounce_secs = 5
  })
  expect(patch).toEqual({
    network: { auto_sync_on_start: false, auto_sync_interval_secs: 0, auto_sync_debounce_secs: 5 },
  })
})

test('the limits for queues are configured', () => {
  const patch = patchAfter((c) => {
    c.playback.queue_prune_min_duration_secs = 0
    c.playback.queue_max_saved = 7
  })
  expect(patch).toEqual({ playback: { queue_prune_min_duration_secs: 0, queue_max_saved: 7 } })
})

test('mirroring is configured', () => {
  const patch = patchAfter((c) => {
    c.storage.mirror_max_concurrent = 2
    c.storage.mirror_max_bytes_per_sec = 1_500_000
    c.storage.local['default']!.auto_mirror = true
    c.storage.s3['cloud']!.auto_mirror = true
  })
  expect(patch).toEqual({
    storage: {
      mirror_max_concurrent: 2,
      mirror_max_bytes_per_sec: 1_500_000,
      local: { default: { auto_mirror: true } },
      s3: { cloud: { auto_mirror: true } },
    },
  })
})

test('GitHub is configured', () => {
  const patch = patchAfter((c) => {
    c.github = { token: '***', repo: 'me/music', default_labels: ['app'], base_url: '' }
  })
  expect(patch).toEqual({ github: { repo: 'me/music', default_labels: ['app'] } })
  expect(patchAfter((c) => (c.github.token = 'new'))).toEqual({ github: { token: 'new' } })
  expect(patchAfter((c) => (c.github.token = null))).toEqual({ github: { token: null } })
})

test('storages are added and removed', () => {
  const usb = { ...config().storage.local['default']!, path: '/mnt/usb' }
  const patch = patchAfter((c) => {
    c.storage.local = { usb }
    c.storage.s3 = {}
  })
  expect(patch).toEqual({
    storage: { local: { usb }, remove_local: ['default'], remove_s3: ['cloud'] },
  })
  const bucket = { ...config().storage.s3['cloud']!, access_key_id: null, endpoint: null }
  const added = patchAfter((c) => (c.storage.s3['b'] = bucket)).storage?.s3?.['b']
  expect(added).not.toHaveProperty('access_key_id')
  expect(added).toMatchObject({ bucket: 'music', region: 'eu' })
})
