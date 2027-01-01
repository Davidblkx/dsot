import { mockIPC, clearMocks } from '@tauri-apps/api/mocks'
import { afterEach, describe, expect, test, vi } from 'vitest'

import { ApiClientError, isDesktopWindow } from '../src/lib/client'
import { HttpDsotClient } from '../src/lib/client/http'
import { TauriDsotClient } from '../src/lib/client/tauri'

function server(status: number, body: unknown) {
  const onUnauthorized = vi.fn()
  const text = typeof body === 'string' ? body : JSON.stringify(body)
  const fetch = vi.fn(async (_url: string, _init: RequestInit) => new Response(text, { status }))
  const options = { fetch: fetch as unknown as typeof globalThis.fetch, onUnauthorized }
  return { client: new HttpDsotClient(options), fetch, onUnauthorized }
}

describe('HTTP', () => {
  test('artists are curated and tasks are controlled', async () => {
    const { client, fetch } = server(200, { cancelled: true, cleared: 2 })
    await client.duplicateArtistGroups()
    await client.mergeArtists({ target_id: 'a', source_ids: ['b'] })
    await client.enrichArtist('a', { name: 'Low' })
    await client.searchCatalogArtists('AC/DC', 'deezer')
    await client.lookupCatalogArtist('deezer', '1/2')
    await client.listTasks()
    expect(await client.cancelTask(7)).toBe(true)
    expect(await client.clearFinishedTasks()).toBe(2)
    const calls = fetch.mock.calls.map(([url, init]) => [init.method, url, init.body])
    expect(calls).toEqual([
      ['GET', '/api/v1/artists/duplicates', undefined],
      ['POST', '/api/v1/artists/merge', '{"target_id":"a","source_ids":["b"]}'],
      ['POST', '/api/v1/artists/a/enrich', '{"name":"Low"}'],
      ['GET', '/api/v1/catalog/artists/search?q=AC%2FDC&provider=deezer', undefined],
      ['GET', '/api/v1/catalog/artists/deezer/1%2F2', undefined],
      ['GET', '/api/v1/tasks', undefined],
      ['POST', '/api/v1/tasks/7/cancel', undefined],
      ['POST', '/api/v1/tasks/clear', undefined],
    ])
  })

  test('playlists and queues are managed', async () => {
    const { client, fetch } = server(200, {})
    await client.createPlaylist({ name: 'Mix' })
    await client.addToPlaylist('p', ['c'])
    await client.addReleaseToPlaylist('p', 'r')
    await client.reorderPlaylistItem('p', 'i', 2)
    await client.removePlaylistItem('p', 'i')
    await client.startQueue({ release_id: 'r' })
    await client.enqueue(['c'], true)
    await client.nextQueueItem('q', { from: 'i', ended: true })
    await client.setQueueLoop('q', 'track')
    await client.setActiveQueueItem('q', 'i')
    await client.syncQueueToPlaylist('q', 'p')
    await client.saveQueueAsPlaylist('q', 'Mix')
    const calls = fetch.mock.calls.map(([url, init]) => [init.method, url, init.body])
    expect(calls).toEqual([
      ['POST', '/api/v1/playlists', '{"name":"Mix"}'],
      ['POST', '/api/v1/playlists/p/items', '{"recording_ids":["c"]}'],
      ['POST', '/api/v1/playlists/p/items', '{"release_id":"r"}'],
      ['POST', '/api/v1/playlists/p/reorder', '{"item_id":"i","new_index":2}'],
      ['DELETE', '/api/v1/playlists/p/items/i', undefined],
      ['POST', '/api/v1/queues/start', '{"release_id":"r"}'],
      ['POST', '/api/v1/queues/enqueue', '{"recording_ids":["c"],"next":true}'],
      ['POST', '/api/v1/queues/q/next', '{"from":"i","ended":true}'],
      ['PUT', '/api/v1/queues/q/loop', '{"mode":"track"}'],
      ['PUT', '/api/v1/queues/q/active-item', '{"item_id":"i"}'],
      ['POST', '/api/v1/queues/q/sync-playlist', '{"playlist_id":"p"}'],
      ['POST', '/api/v1/queues/q/save-playlist', '{"name":"Mix"}'],
    ])
  })

  test('albums, composers and editions are managed', async () => {
    const { client, fetch } = server(200, [])
    await client.listAlbums()
    await client.updateReleaseGroup('g', { first_release_year: null })
    await client.setAlbumComposers('g', ['c'])
    await client.addAlbumContributor('g', 'a')
    await client.removeAlbumContributor('g', 'a')
    await client.createComposer({ name: 'Satie' })
    await client.updateComposer('c', { sort_name: '' })
    await client.deleteComposer('c')
    await client.editionCandidates('r')
    await client.previewVirtualEdition('r', 'deezer', '5')
    const calls = fetch.mock.calls.map(([url, init]) => [init.method, url, init.body])
    expect(calls).toEqual([
      ['GET', '/api/v1/albums', undefined],
      ['PATCH', '/api/v1/release-groups/g', '{"first_release_year":null}'],
      ['PUT', '/api/v1/release-groups/g/composers', '{"composer_ids":["c"]}'],
      ['POST', '/api/v1/release-groups/g/contributors', '{"artist_id":"a"}'],
      ['DELETE', '/api/v1/release-groups/g/contributors/a', undefined],
      ['POST', '/api/v1/composers', '{"name":"Satie"}'],
      ['PATCH', '/api/v1/composers/c', '{"sort_name":""}'],
      ['DELETE', '/api/v1/composers/c', undefined],
      ['GET', '/api/v1/releases/r/edition-candidates', undefined],
      [
        'POST',
        '/api/v1/releases/r/virtual-edition/preview',
        '{"provider":"deezer","external_id":"5"}',
      ],
    ])
  })

  test('requests have the right method, path and body', async () => {
    const { client, fetch } = server(200, {})
    await client.search('a&b')
    await client.listReleases({ artist: 'x' })
    await client.listInbox()
    await client.updateArtist('a/b', { name: 'Low' })
    await client.unpinFile('f')
    await client.catalogImport('deezer:1')
    await client.logout()
    const calls = fetch.mock.calls.map(([url, init]) => [init.method, url, init.body])
    expect(calls).toEqual([
      ['GET', '/api/v1/search?q=a%26b', undefined],
      ['GET', '/api/v1/releases?artist=x', undefined],
      ['GET', '/api/v1/inbox', undefined],
      ['PATCH', '/api/v1/artists/a%2Fb', '{"name":"Low"}'],
      ['DELETE', '/api/v1/files/f/pin', undefined],
      ['POST', '/api/v1/catalog/import', '{"release_ref":"deezer:1"}'],
      ['POST', '/api/v1/auth/logout', undefined],
    ])
    const [, init] = fetch.mock.calls[3] ?? []
    expect(init).toMatchObject({
      credentials: 'same-origin',
      headers: { 'content-type': 'application/json' },
    })
  })

  test('errors have a status, a code and a message', async () => {
    const body = { error: { code: 'not_found', message: 'no such artist' } }
    const { client, onUnauthorized } = server(404, body)
    const error = await client.getArtist('x').catch((error: unknown) => error)
    expect(error).toBeInstanceOf(ApiClientError)
    expect(error).toMatchObject({ status: 404, code: 'not_found', message: 'no such artist' })
    expect(onUnauthorized).not.toHaveBeenCalled()
    await expect(server(502, '<html>').client.listArtists()).rejects.toMatchObject({ status: 502 })
  })

  test('errors keep what a confirmation needs', async () => {
    const error = { code: 'library_not_empty', message: 'x', details: { artists: 2 } }
    const { client, fetch } = server(409, { error })
    await expect(client.pairDevice('t')).rejects.toMatchObject(error)
    expect(fetch.mock.calls[0]?.[1].body).toBe('{"ticket":"t","replace":false}')
  })

  test('a lost session is reported, a wrong password is not', async () => {
    const { client, onUnauthorized } = server(401, { error: { code: 'x', message: 'y' } })
    await expect(client.login('wrong')).rejects.toMatchObject({ status: 401 })
    expect(onUnauthorized).not.toHaveBeenCalled()
    await expect(client.listArtists()).rejects.toMatchObject({ status: 401 })
    expect(onUnauthorized).toHaveBeenCalledOnce()
  })

  test('an unreachable server is an error as well', async () => {
    const fetch = vi.fn().mockRejectedValue(new TypeError('failed'))
    const client = new HttpDsotClient({ fetch })
    await expect(client.health()).rejects.toMatchObject({ status: 0, code: 'unreachable' })
  })
})

describe('desktop', () => {
  afterEach(clearMocks)

  test('commands get their arguments and errors keep their status', async () => {
    const calls: unknown[] = []
    mockIPC((command, args) => {
      calls.push([command, args])
      if (command === 'get_artist') throw { status: 404, code: 'not_found', message: 'gone' }
      return []
    })
    const client = new TauriDsotClient()
    await client.catalogImport('deezer:1')
    await expect(client.getArtist('x')).rejects.toMatchObject({ status: 404, message: 'gone' })
    expect(calls).toEqual([
      ['catalog_import', { releaseRef: 'deezer:1' }],
      ['get_artist', { id: 'x' }],
    ])
  })

  test('only the main window is the desktop app', () => {
    const scope = (label: string) => ({
      __TAURI_INTERNALS__: { metadata: { currentWindow: { label } } },
    })
    expect(isDesktopWindow(scope('main'))).toBe(true)
    expect(isDesktopWindow(scope('remote-1'))).toBe(false)
    expect(isDesktopWindow({})).toBe(false)
  })
})
