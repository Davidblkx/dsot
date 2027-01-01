import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import type { MergeArtistsReport } from '../src/lib/client'
import ArtistAggregatorView from '../src/routes/ArtistAggregatorView.svelte'
import ArtistDetailView from '../src/routes/ArtistDetailView.svelte'
import { artist, discography, fakeClient, show } from './fakes'

const acdc = artist('a1', 'AC/DC', { release_count: 4 })
const other = artist('a2', 'ACDC', { release_count: 1 })
const low = artist('a3', 'Low', { release_count: 2 })
const ALIASES: Record<string, string[]> = { a1: ['Acca Dacca'], a2: ['acca dacca', 'AC-DC'] }

const details = (id: string) => {
  const found = [acdc, other, low].find((artist) => artist.id === id)
  const aliases = (ALIASES[id] ?? []).map((name) => ({ id: name, artist_id: id, name }))
  return { ...found, aliases, release_groups: [], discography: discography() }
}
const report = (changes: Partial<MergeArtistsReport> = {}): MergeArtistsReport => ({
  target: acdc,
  merged_count: 1,
  aliases_added: 2,
  release_groups_moved: 1,
  recordings_moved: 10,
  external_ids_moved: 0,
  contributions_moved: 0,
  ...changes,
})
const aggregator = () =>
  fakeClient({
    duplicateArtistGroups: [{ key: 'acdc', artists: [acdc, other] }],
    listArtists: [acdc, other, low],
    getArtist: details,
    mergeArtists: report(),
  })

test('suggested duplicates are reviewed and merged', async () => {
  const client = aggregator()
  show(client, ArtistAggregatorView)
  const user = userEvent.setup()
  expect(await screen.findByText('AC/DC (4 releases) + ACDC (1 release)')).toBeVisible()
  await user.click(screen.getByRole('button', { name: 'Review & merge' }))
  const dialog = within(await screen.findByRole('dialog'))
  expect(dialog.getByLabelText('Keep AC/DC')).toBeChecked()
  expect(await dialog.findByText('New aliases: ACDC, AC-DC')).toBeVisible()
  expect(dialog.getByLabelText('Result')).toHaveTextContent('AC/DC will have 5 releases.')
  expect(dialog.getByText(/files on disk are not modified/)).toBeVisible()

  // The one that stays has to be one of them.
  const merge = dialog.getByRole('button', { name: 'Merge' })
  await user.click(dialog.getByLabelText('Include AC/DC'))
  expect(merge).toBeDisabled()
  await user.click(dialog.getByLabelText('Include AC/DC'))
  await user.click(dialog.getByLabelText('Keep ACDC'))
  expect(dialog.getByText('New aliases: AC/DC')).toBeVisible()
  await user.click(dialog.getByLabelText('Keep AC/DC'))
  await user.click(merge)
  expect(await screen.findByRole('status')).toHaveTextContent('Merged 1 artist into AC/DC')
  expect(client.mergeArtists).toHaveBeenCalledWith({ target_id: 'a1', source_ids: ['a2'] })
  expect(client.duplicateArtistGroups).toHaveBeenCalledTimes(2)
  expect(screen.queryByRole('dialog')).toBeNull()
})

test('any artists can be selected and merged', async () => {
  const client = aggregator()
  show(client, ArtistAggregatorView)
  const user = userEvent.setup()
  await user.click(await screen.findByLabelText('Select Low'))
  expect(screen.getByRole('button', { name: 'Merge 1 selected' })).toBeDisabled()
  await user.type(screen.getByLabelText('Filter artists'), 'acd')
  expect(screen.queryByLabelText('Select Low')).toBeNull()
  await user.click(screen.getByLabelText('Select ACDC'))
  await user.click(screen.getByRole('button', { name: 'Merge 2 selected' }))
  await user.click(screen.getByLabelText('Keep ACDC'))
  await user.click(screen.getByRole('button', { name: 'Merge' }))
  const request = { target_id: 'a2', source_ids: ['a3'] }
  await waitFor(() => expect(client.mergeArtists).toHaveBeenCalledWith(request))
  expect(await screen.findByRole('button', { name: 'Merge 0 selected' })).toBeDisabled()
})

test('a failed merge can be tried again', async () => {
  const client = fakeClient({
    duplicateArtistGroups: [{ key: 'acdc', artists: [acdc, other] }],
    listArtists: [acdc, other],
    getArtist: details,
    mergeArtists: () => Promise.reject(new Error('disk full')),
  })
  show(client, ArtistAggregatorView)
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Review & merge' }))
  await user.click(screen.getByRole('button', { name: 'Merge' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('disk full')
  expect(screen.getByRole('button', { name: 'Merge' })).toBeEnabled()
})

test('only empty fields are filled unless asked for', async () => {
  const hit = {
    provider: 'musicbrainz',
    external_id: 'm1',
    mbid: 'm1',
    name: 'AC/DC',
    sort_name: 'ACDC',
    disambiguation: 'Australian hard rock band',
  }
  const current = { ...details('a2'), sort_name: 'Acdc', disambiguation: null }
  const client = fakeClient({
    getArtist: current,
    listReleases: [],
    catalogProviders: [{ name: 'musicbrainz', available: true, enabled: true, reason: null }],
    searchCatalogArtists: {
      results: [hit],
      errors: [{ provider: 'discogs', message: 'HTTP 503' }],
    },
    lookupCatalogArtist: { ...hit, aliases: ['AC-DC', 'Akka Dakka'] },
    enrichArtist: {},
  })
  show(client, ArtistDetailView, { id: 'a2' })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Enrich from catalog' }))
  expect(await screen.findByText('Discogs did not answer: HTTP 503')).toBeVisible()
  expect(client.searchCatalogArtists).toHaveBeenCalledWith('ACDC', undefined)
  await user.selectOptions(screen.getByLabelText('Catalog'), 'musicbrainz')
  await user.click(screen.getByRole('button', { name: 'Search' }))
  expect(client.searchCatalogArtists).toHaveBeenLastCalledWith('ACDC', 'musicbrainz')
  await user.click(await screen.findByRole('button', { name: 'Choose AC/DC from MusicBrainz' }))
  expect(client.lookupCatalogArtist).toHaveBeenCalledWith('musicbrainz', 'm1')

  expect(await screen.findByLabelText('Disambiguation')).toBeChecked()
  expect(screen.getByLabelText('MusicBrainz id')).toBeChecked()
  expect(screen.getByLabelText('Name')).not.toBeChecked()
  expect(screen.getByLabelText('Sort name')).not.toBeChecked()
  expect(screen.getByLabelText('Aliases')).not.toBeChecked()
  await user.click(screen.getByLabelText('Name'))
  await user.click(screen.getByLabelText('Aliases'))
  await user.click(screen.getByRole('button', { name: 'Apply' }))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(client.enrichArtist).toHaveBeenCalledWith('a2', {
    name: 'AC/DC',
    disambiguation: 'Australian hard rock band',
    mbid: 'm1',
    add_aliases: ['AC/DC', 'Akka Dakka'],
    external_id: { provider: 'musicbrainz', external_id: 'm1' },
  })
})
