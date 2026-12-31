import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import SearchBar from '../src/components/SearchBar.svelte'
import type { SearchResults } from '../src/lib/client'
import { duration, bytes } from '../src/lib/format'
import { router } from '../src/lib/stores/router.svelte'
import ArtistDetailView from '../src/routes/ArtistDetailView.svelte'
import LibraryView from '../src/routes/LibraryView.svelte'
import ReleaseView from '../src/routes/ReleaseView.svelte'
import SearchView from '../src/routes/SearchView.svelte'
import { artist, fakeClient, release, show } from './fakes'

const NOTHING: SearchResults = {
  artists: [],
  release_groups: [],
  releases: [],
  recordings: [],
  tracks: [],
  inbox_items: [],
  playable_recordings: [],
}
const track = {
  id: 't1',
  mbid: null,
  release_id: 'r1',
  recording_id: 'c1',
  disc_number: 1,
  position: 3,
  title: 'Canada',
  duration_ms: 223_000,
  artist: null,
  playable_asset_id: null,
}
const group = { id: 'g1', mbid: null, artist_id: 'a1', title: 'Trust', primary_type: 'album' }
const details = {
  ...release('r1', 'Trust'),
  release_group: group,
  artist: artist('a1', 'Low'),
  external_ids: [{ provider: 'deezer', external_id: '302127' }],
  tracks: [track],
}

test('numbers are formatted', () => {
  expect([duration(223_000), duration(3_661_000), duration(null)]).toEqual(['3:43', '1:01:01', '–'])
  expect([bytes(12), bytes(1536)]).toEqual(['12 B', '1.5 KiB'])
})

test('artists are filtered, sorted and added', async () => {
  const artists = [artist('1', 'The Beatles', { sort_name: 'Beatles, The' }), artist('2', 'Low')]
  const client = fakeClient({ listArtists: artists, createArtist: artist('3', 'Mogwai') })
  show(client, LibraryView)
  const user = userEvent.setup()
  const names = () => screen.getAllByRole('listitem').map((item) => item.textContent?.trim())
  await screen.findByText('Low')
  expect(names()).toEqual(['The Beatles', 'Low'])
  await user.selectOptions(screen.getByLabelText('Sort by'), 'name')
  expect(names()).toEqual(['Low', 'The Beatles'])
  await user.type(screen.getByLabelText('Filter artists'), 'beat')
  expect(names()).toEqual(['The Beatles'])

  await user.click(screen.getByRole('button', { name: 'Add artist' }))
  await user.type(screen.getByLabelText('Name'), 'Mogwai')
  await user.click(screen.getByRole('button', { name: 'Save' }))
  await waitFor(() => expect(router.path).toBe('/artists/3'))
  expect(client.createArtist).toHaveBeenCalledWith({ name: 'Mogwai' })
})

test('the library is shown as a list or as a grid', async () => {
  const artists = [artist('1', 'Low', { release_count: 1 }), artist('2', 'Mogwai')]
  const client = fakeClient({ listArtists: artists })
  const first = show(client, LibraryView)
  const user = userEvent.setup()
  expect(await screen.findByRole('button', { name: 'List' })).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  expect(screen.queryByText('1 release')).toBeNull()
  await user.click(screen.getByRole('button', { name: 'Grid' }))
  const card = screen.getByRole('link', { name: 'Low 1 release' })
  expect(card).toHaveAttribute('href', '/artists/1')
  expect(screen.getByText('0 releases')).toBeVisible()

  first.unmount()
  show(client, LibraryView)
  expect(await screen.findByText('1 release')).toBeVisible()
  await user.click(screen.getByRole('button', { name: 'List' }))
  expect(localStorage.getItem('dsot.library.view')).toBe('list')
})

test('an artist is shown, changed and deleted', async () => {
  const low = {
    ...artist('a1', 'Low', { sort_name: 'Low' }),
    aliases: [{ id: 'l1', artist_id: 'a1', name: 'LOW' }],
    release_groups: [group],
  }
  const client = fakeClient({
    getArtist: low,
    listReleases: [release('r1', 'Trust')],
    getRelease: details,
    updateArtist: low,
    addArtistAlias: {},
    deleteArtist: undefined,
  })
  show(client, ArtistDetailView, { id: 'a1' })
  const user = userEvent.setup()
  expect(await screen.findByText('LOW')).toBeVisible()
  expect(client.getRelease).not.toHaveBeenCalled()
  await user.click(screen.getByText('Trust', { selector: 'strong' }))
  expect(await screen.findByText('Canada')).toBeInTheDocument()
  expect(screen.getByText('3:43')).toBeInTheDocument()

  await user.click(screen.getByRole('button', { name: 'Edit' }))
  await user.type(screen.getByLabelText('Disambiguation'), 'Duluth')
  await user.click(screen.getByRole('button', { name: 'Save' }))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  const patch = { name: 'Low', sort_name: 'Low', disambiguation: 'Duluth' }
  expect(client.updateArtist).toHaveBeenCalledWith('a1', patch)

  await user.click(screen.getByRole('button', { name: 'Add alias' }))
  await user.type(screen.getByLabelText('Name'), 'Low (band)')
  await user.click(screen.getByRole('button', { name: 'Save' }))
  await waitFor(() => expect(client.addArtistAlias).toHaveBeenCalledWith('a1', 'Low (band)'))

  await user.click(screen.getByRole('button', { name: 'Delete' }))
  expect(client.deleteArtist).not.toHaveBeenCalled()
  const dialog = await screen.findByRole('dialog', { name: 'Delete Low?' })
  await user.click(within(dialog).getByRole('button', { name: 'Delete' }))
  await waitFor(() => expect(router.path).toBe('/'))
  expect(client.deleteArtist).toHaveBeenCalledWith('a1')
})

test('tracks are added to a release', async () => {
  const client = fakeClient({ getRelease: details, createRecording: { id: 'c2' }, createTrack: {} })
  show(client, ReleaseView, { id: 'r1' })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Add track' }))
  await user.type(screen.getByLabelText('Title'), 'Candy Girl')
  await user.type(screen.getByLabelText('Length'), '2:05')
  await user.click(screen.getByRole('button', { name: 'Save' }))
  await waitFor(() => expect(client.createTrack).toHaveBeenCalled())
  const recording = { title: 'Candy Girl', artist_id: 'a1', duration_ms: 125_000 }
  expect(client.createRecording).toHaveBeenCalledWith(recording)
  expect(client.createTrack).toHaveBeenCalledWith({
    release_id: 'r1',
    recording_id: 'c2',
    disc_number: 1,
    position: 4,
  })
})

test('the search bar waits for a pause, and / focuses it', async () => {
  show(fakeClient(), SearchBar)
  const user = userEvent.setup()
  await user.keyboard('/')
  const input = screen.getByRole('searchbox')
  expect(input).toHaveFocus()
  await user.type(input, 'a/b')
  expect(input).toHaveValue('a/b')
  expect(router.path).toBe('/')
  await waitFor(() => expect(router.path).toBe('/search'))
  expect(router.query('q')).toBe('a/b')
})

test('results are grouped and linked', async () => {
  const recording = { id: 'c1', mbid: null, title: 'Canada', duration_ms: null, isrc: null }
  let answer: unknown = {
    ...NOTHING,
    artists: [artist('a1', 'Canada')],
    recordings: [{ ...recording, artist_id: null }],
    tracks: [track, { ...track, id: 't2', recording_id: 'c9', title: 'Canada (live)' }],
  }
  const client = fakeClient({
    search: () => {
      if (answer instanceof Error) throw answer
      return answer
    },
  })
  router.go('/search?q=canada')
  show(client, SearchView)
  const headings = async () => (await screen.findAllByRole('heading')).map((h) => h.textContent)
  await screen.findByText('Artists')
  expect(await headings()).toEqual(['Search', 'Artists', 'Recordings'])
  const links = screen.getAllByRole('link').map((link) => link.getAttribute('href'))
  expect(links).toEqual(['/artists/a1', '/recordings/c1', '/releases/r1'])

  answer = NOTHING
  router.go('/search?q=xyz')
  expect(await screen.findByText(/Nothing in the library matches/)).toBeVisible()
  answer = new Error('disk full')
  router.go('/search?q=xy')
  expect(await screen.findByRole('alert')).toHaveTextContent('disk full')
})
