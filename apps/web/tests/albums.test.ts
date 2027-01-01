import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import type { ReleaseGroupDetails } from '../src/lib/client'
import { router } from '../src/lib/stores/router.svelte'
import AlbumView from '../src/routes/AlbumView.svelte'
import ArtistDetailView from '../src/routes/ArtistDetailView.svelte'
import ComposerDetailView from '../src/routes/ComposerDetailView.svelte'
import LibraryView from '../src/routes/LibraryView.svelte'
import ReleaseView from '../src/routes/ReleaseView.svelte'
import SearchView from '../src/routes/SearchView.svelte'
import {
  album,
  artist,
  composer,
  discography,
  fakeClient,
  group,
  release,
  releaseDetails,
  show,
} from './fakes'

const ALBUMS = [
  album('1', 'Trust', { effective_year: 2002 }),
  album('2', 'Kind of Blue', {
    artist_name: 'Miles Davis',
    effective_year: 1959,
    release_count: 3,
    effective_release_id: null,
  }),
  album('3', 'Ágætis byrjun', { artist_name: '', primary_type: 'live' }),
]
const chopin = composer('c1', 'Chopin', { sort_name: 'Chopin, Frédéric' })
const satie = composer('c2', 'Satie')
const deluxe = release('r1', 'Trust (Deluxe)', { release_date: '2012-01-01' })
const original = release('r2', 'Trust', { country: 'US', derived_from_release_id: 'r1' })

const hrefs = () => screen.getAllByRole('link').map((link) => link.getAttribute('href'))

test('the library switches between artists, albums and composers, and remembers it', async () => {
  const composers = [
    { ...chopin, album_count: 2 },
    { ...satie, album_count: 1 },
  ]
  const client = fakeClient({
    listArtists: [artist('a1', 'Low')],
    listAlbums: ALBUMS,
    listComposers: composers,
    createComposer: composer('c3', 'Ravel'),
  })
  const first = show(client, LibraryView)
  const user = userEvent.setup()
  expect(await screen.findByText('Low')).toBeVisible()
  expect(client.listAlbums).not.toHaveBeenCalled()
  await user.click(screen.getByRole('tab', { name: 'Albums' }))
  expect(await screen.findByText('Trust')).toBeVisible()
  await user.click(screen.getByRole('tab', { name: 'Composers' }))
  expect(await screen.findByText('2 albums')).toBeVisible()
  first.unmount()

  show(client, LibraryView)
  expect(screen.getByRole('tab', { name: 'Composers' })).toHaveAttribute('aria-selected', 'true')
  expect(await screen.findByText('Satie')).toBeVisible()
  expect(hrefs()).toEqual(['/composers/c1', '/composers/c2'])
  await user.click(screen.getByRole('button', { name: 'Add composer' }))
  await user.type(screen.getByLabelText('Name'), 'Ravel')
  await user.click(screen.getByRole('button', { name: 'Save' }))
  await waitFor(() => expect(router.path).toBe('/composers/c3'))
  expect(client.createComposer).toHaveBeenCalledWith({ name: 'Ravel' })
})

test('albums are sorted and filtered, and open their edition', async () => {
  localStorage.setItem('dsot.library.tab', 'albums')
  show(fakeClient({ listAlbums: ALBUMS }), LibraryView)
  const user = userEvent.setup()
  const names = () =>
    screen.getAllByRole('listitem').map((item) => item.textContent?.replace(/\s+/g, ' ').trim())
  await screen.findByText('Trust')
  expect(hrefs()).toEqual(['/releases/r-3', '/albums/2', '/releases/r-1'])
  expect(names()).toEqual([
    'Ágætis byrjun Unknown artist Live album',
    'Kind of Blue Miles Davis · 1959 3 editions',
    'Trust Low · 2002',
  ])
  const sort = screen.getByLabelText('Sort by')
  await user.selectOptions(sort, 'year')
  expect(hrefs()).toEqual(['/albums/2', '/releases/r-1', '/releases/r-3'])
  await user.selectOptions(sort, 'recently added')
  expect(hrefs()).toEqual(['/releases/r-3', '/albums/2', '/releases/r-1'])
  await user.click(screen.getByRole('button', { name: 'Grid' }))
  await user.type(screen.getByLabelText('Filter albums'), 'miles')
  expect(names()).toEqual(['Kind of Blue Miles Davis · 1959 3 editions'])
})

test('the albums of an artist are in sections, without empty ones', async () => {
  const low = {
    ...artist('a1', 'Low'),
    aliases: [],
    release_groups: [],
    discography: discography({
      albums: [album('1', 'Trust', { effective_year: 2002 })],
      appears_on: [album('2', 'Duets', { artist_name: 'Nina', effective_release_id: null })],
    }),
  }
  show(fakeClient({ getArtist: low }), ArtistDetailView, { id: 'a1' })
  const albums = await screen.findByRole('region', { name: 'Albums' })
  expect(within(albums).getByRole('link')).toHaveTextContent('2002 Trust')
  const others = screen.getByRole('region', { name: 'Appears On' })
  expect(within(others).getByRole('link')).toHaveTextContent('– Duets Nina')
  expect(screen.getAllByRole('region')).toHaveLength(2)
  expect(hrefs()).toEqual(['/releases/r-1', '/albums/2'])
})

test('editions are switched, and one becomes the default', async () => {
  const shown = releaseDetails(original, { editions: [original, deluxe], derived_from: deluxe })
  const client = fakeClient({ getRelease: shown, updateReleaseGroup: group('g1', 'Trust') })
  show(client, ReleaseView, { id: 'r2' })
  const user = userEvent.setup()
  const editions = within(await screen.findByRole('region', { name: 'Editions' }))
  expect(editions.getByRole('heading')).toHaveTextContent('Editions (2)')
  const current = editions.getByRole('link', { current: 'page' })
  expect(current).toHaveTextContent('2002 · US · CD Trust')
  expect(editions.getByText('Virtual')).toBeVisible()
  expect(screen.getByText('Virtual edition')).toBeVisible()
  const source = screen.getByRole('link', { name: 'Trust (Deluxe) (2012 · CD)' })
  expect(source).toHaveAttribute('href', '/releases/r1')
  expect(screen.queryByRole('button', { name: 'Create edition from catalog' })).toBeNull()

  await user.click(editions.getByRole('button', { name: 'Set 2012 · CD as default' }))
  const patch = { default_release_id: 'r1' }
  expect(client.updateReleaseGroup).toHaveBeenCalledWith('g1', patch)
  await waitFor(() => expect(client.getRelease).toHaveBeenCalledTimes(2))
})

test('a single release has no list of editions', async () => {
  show(fakeClient({ getRelease: releaseDetails(deluxe) }), ReleaseView, { id: 'r1' })
  expect(await screen.findByRole('button', { name: 'Create edition from catalog' })).toBeVisible()
  expect(screen.queryByRole('region', { name: 'Editions' })).toBeNull()
  expect(screen.queryByText('Virtual edition')).toBeNull()
})

test('the details of an album are edited', async () => {
  const trust = group('g1', 'Trust', { first_release_year: 2002 })
  const guest = artist('a2', 'Guest')
  const shown = releaseDetails(deluxe, {
    release_group: trust,
    composers: [chopin],
    contributors: [guest],
  })
  let refuse = true
  const client = fakeClient({
    getRelease: shown,
    listArtists: [artist('a1', 'Low'), guest, artist('a3', 'Other', { disambiguation: 'UK' })],
    listComposers: [chopin, satie],
    updateReleaseGroup: trust,
    setAlbumComposers: [satie],
    addAlbumContributor: [guest, artist('a3', 'Other')],
    removeAlbumContributor: () => {
      if (refuse) throw new Error('disk full')
      return []
    },
  })
  show(client, ReleaseView, { id: 'r1' })
  const user = userEvent.setup()
  expect(await screen.findByRole('link', { name: 'Chopin' })).toHaveAttribute(
    'href',
    '/composers/c1',
  )
  await user.click(screen.getByRole('button', { name: 'Edit album' }))
  const dialog = within(screen.getByRole('dialog', { name: 'Edit album' }))
  await user.clear(dialog.getByLabelText('Original year'))
  await user.selectOptions(dialog.getByLabelText('Type'), 'Live album')
  await user.click(await dialog.findByRole('button', { name: 'Remove Chopin' }))
  await user.selectOptions(dialog.getByLabelText('Add composer'), 'Satie')
  const artists = dialog.getByLabelText('Add artist')
  expect(within(artists).queryByText('Low')).toBeNull()
  await user.selectOptions(artists, 'Other (UK)')
  await user.click(dialog.getByRole('button', { name: 'Remove Guest' }))
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  expect(await dialog.findByRole('alert')).toHaveTextContent('disk full')
  const patch = { primary_type: 'live', first_release_year: null }
  expect(client.updateReleaseGroup).toHaveBeenCalledWith('g1', patch)
  expect(client.setAlbumComposers).toHaveBeenCalledWith('g1', ['c2'])
  expect(client.addAlbumContributor).toHaveBeenCalledWith('g1', 'a3')
  expect(client.removeAlbumContributor).toHaveBeenCalledWith('g1', 'a2')

  // What worked is not sent again.
  refuse = false
  await user.click(dialog.getByRole('button', { name: 'Save' }))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(client.setAlbumComposers).toHaveBeenCalledTimes(1)
  expect(client.addAlbumContributor).toHaveBeenCalledTimes(1)
})

test('an album without a default lets the user choose', async () => {
  const shown: ReleaseGroupDetails = {
    ...group('g1', 'Trust'),
    artist: artist('a1', 'Low'),
    releases: [original, deluxe],
    effective_release_id: null,
    effective_year: 2002,
    composers: [],
    contributors: [],
  }
  let answer = shown
  const client = fakeClient({ getReleaseGroup: () => answer, deleteReleaseGroup: undefined })
  router.go('/albums/g1?open=1')
  const first = show(client, AlbumView, { id: 'g1' })
  expect(await screen.findByText(/Choose an edition/)).toBeVisible()
  expect(hrefs()).toEqual(['/artists/a1', '/albums/g1', '/releases/r2', '/releases/r1'])
  first.unmount()

  answer = { ...shown, default_release_id: 'r1', effective_release_id: 'r1' }
  const second = show(client, AlbumView, { id: 'g1' })
  await waitFor(() => expect(router.path).toBe('/releases/r1'))
  second.unmount()
  router.go('/albums/g1')
  const third = show(client, AlbumView, { id: 'g1' })
  expect(await screen.findByText('Default')).toBeVisible()
  expect(router.path).toBe('/albums/g1')
  third.unmount()

  answer = { ...shown, releases: [] }
  show(client, AlbumView, { id: 'g1' })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Delete' }))
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Delete' }))
  await waitFor(() => expect(router.path).toBe('/artists/a1'))
  expect(client.deleteReleaseGroup).toHaveBeenCalledWith('g1')
})

test('a composer is shown with albums, changed and deleted', async () => {
  const client = fakeClient({
    getComposer: { ...chopin, albums: [album('1', 'Nocturnes', { effective_year: 1965 })] },
    updateComposer: chopin,
    deleteComposer: undefined,
  })
  show(client, ComposerDetailView, { id: 'c1' })
  const user = userEvent.setup()
  const link = await screen.findByRole('link')
  expect(link).toHaveTextContent('1965 Nocturnes Low')
  expect(link).toHaveAttribute('href', '/releases/r-1')
  await user.click(screen.getByRole('button', { name: 'Edit' }))
  await user.type(screen.getByLabelText('Disambiguation'), 'pianist')
  await user.click(screen.getByRole('button', { name: 'Save' }))
  await waitFor(() => expect(client.getComposer).toHaveBeenCalledTimes(2))
  expect(client.updateComposer).toHaveBeenCalledWith('c1', {
    name: 'Chopin',
    sort_name: 'Chopin, Frédéric',
    disambiguation: 'pianist',
  })
  await user.click(screen.getByRole('button', { name: 'Delete' }))
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Delete' }))
  await waitFor(() => expect(router.path).toBe('/'))
  expect(client.deleteComposer).toHaveBeenCalledWith('c1')
})

test('composers and albums are found', async () => {
  const found = {
    artists: [],
    composers: [chopin],
    release_groups: [group('g1', 'Trust', { first_release_year: 2002 })],
    releases: [],
    recordings: [],
    tracks: [],
    inbox_items: [],
    playlists: [],
    playable_recordings: [],
  }
  router.go('/search?q=x')
  show(fakeClient({ search: found }), SearchView)
  expect(await screen.findByRole('heading', { name: 'Composers' })).toBeVisible()
  expect(screen.getByText('Studio album · 2002')).toBeVisible()
  expect(hrefs()).toEqual(['/composers/c1', '/albums/g1?open=1'])
})
