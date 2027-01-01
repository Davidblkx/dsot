import { screen, waitFor, within } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import type { EditionCandidate, TrackDetails, VirtualEditionPreview } from '../src/lib/client'
import { router } from '../src/lib/stores/router.svelte'
import ReleaseView from '../src/routes/ReleaseView.svelte'
import { fakeClient, release, releaseDetails, show } from './fakes'

const candidate = (id: string, changes: Partial<EditionCandidate>): EditionCandidate => ({
  provider: 'musicbrainz',
  external_id: id,
  title: 'Kind of Blue',
  artist: 'Miles Davis',
  release_date: null,
  track_count: null,
  country: null,
  format: null,
  label: null,
  in_library: false,
  ...changes,
})
const track = (position: number, title: string): TrackDetails => ({
  id: `t${position}`,
  mbid: null,
  release_id: 'r1',
  recording_id: `c${position}`,
  disc_number: 1,
  position,
  title,
  duration_ms: 60_000,
  artist: null,
  playable_asset_id: `f${position}`,
})
const source = releaseDetails(release('r1', 'Kind of Blue (Deluxe)'), {
  tracks: [track(1, 'So What'), track(2, 'Blue in Green'), track(3, 'Blue in Green (take 2)')],
})
const catalogTrack = (position: number, title: string) => ({
  disc_number: 1,
  position,
  title,
  recording: { title, duration_ms: 61_000 },
})
const preview: VirtualEditionPreview = {
  provider: 'musicbrainz',
  catalog_release: {
    external_id: 'm1',
    mbid: 'm1',
    title: 'Kind of Blue',
    release_date: '1959-08-17',
    barcode: null,
    format: 'Vinyl',
    label: 'Columbia',
    country: 'US',
    tracks: [],
  },
  source_tracks: source.tracks,
  matches: [
    {
      catalog_track: catalogTrack(1, 'So What'),
      suggested_recording_id: 'c1',
      confidence: 'exact',
    },
    {
      catalog_track: catalogTrack(2, 'Blue in Green'),
      suggested_recording_id: 'c2',
      confidence: 'likely',
    },
    {
      catalog_track: catalogTrack(3, 'All Blues'),
      suggested_recording_id: null,
      confidence: 'unmatched',
    },
  ],
}
const report = {
  candidates: [
    candidate('m1', { release_date: '1959-08-17', country: 'US', track_count: 5, format: 'Vinyl' }),
    candidate('m2', { release_date: '1997', in_library: true }),
    candidate('m3', {}),
  ],
  problems: [{ provider: 'discogs', message: 'no token' }],
}

test('an edition is chosen, its tracks are mapped, and it is opened', async () => {
  const created = releaseDetails(release('r9', 'Kind of Blue', { derived_from_release_id: 'r1' }), {
    derived_from: source,
  })
  const client = fakeClient({
    getRelease: source,
    editionCandidates: report,
    previewVirtualEdition: preview,
    createVirtualEdition: created,
  })
  show(client, ReleaseView, { id: 'r1' })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Create edition from catalog' }))
  const dialog = within(screen.getByRole('dialog'))
  const list = within(await dialog.findByRole('list', { name: 'Editions in the catalogs' }))
  const rows = list.getAllByRole('listitem')
  expect(rows[0]).toHaveTextContent('1959-08-17 Kind of Blue US 5 tracks · Vinyl · MusicBrainz')
  expect(rows[1]).toHaveTextContent('In the library')
  expect(rows[2]).toHaveTextContent('No date')
  expect(list.getAllByRole('button')).toHaveLength(2)
  expect(dialog.getByText('Discogs did not answer: no token')).toBeVisible()

  await user.click(
    list.getByRole('button', { name: 'Use Kind of Blue (1959-08-17) from MusicBrainz' }),
  )
  expect(client.previewVirtualEdition).toHaveBeenCalledWith('r1', 'musicbrainz', 'm1')
  expect(await dialog.findByText('unmatched')).toBeVisible()
  expect(dialog.getByRole('status')).toHaveTextContent('1 track of 3 cannot be played')
  expect(dialog.getByText('exact')).toBeVisible()
  expect(dialog.getByText('likely')).toBeVisible()
  expect(dialog.getByLabelText('Plays for So What')).toHaveValue('c1')
  await user.selectOptions(dialog.getByLabelText('Plays for All Blues'), 'c3')
  expect(dialog.queryByText('unmatched')).toBeNull()
  expect(dialog.queryByRole('status')).toBeNull()
  await user.selectOptions(dialog.getByLabelText('Plays for So What'), 'Nothing')
  expect(dialog.getByText(/nothing is copied/)).toBeVisible()
  expect(dialog.getByLabelText('Set as default edition for this album')).toBeChecked()

  await user.click(dialog.getByRole('button', { name: 'Create edition' }))
  await waitFor(() => expect(router.path).toBe('/releases/r9'))
  expect(screen.queryByRole('dialog')).toBeNull()
  const mapped = (position: number, title: string, recording_id: string | null) => ({
    disc_number: 1,
    position,
    title,
    recording_id,
    duration_ms: 61_000,
  })
  expect(client.createVirtualEdition).toHaveBeenCalledWith('r1', {
    title: 'Kind of Blue',
    release_date: '1959-08-17',
    country: 'US',
    format: 'Vinyl',
    label: 'Columbia',
    barcode: null,
    mbid: 'm1',
    provider: 'musicbrainz',
    external_id: 'm1',
    tracks: [
      mapped(1, 'So What', null),
      mapped(2, 'Blue in Green', 'c2'),
      mapped(3, 'All Blues', 'c3'),
    ],
    set_as_default: true,
  })
})

test('failures leave the choice open', async () => {
  const fail = (message: string) => () => {
    throw new Error(message)
  }
  const client = fakeClient({
    getRelease: source,
    editionCandidates: report,
    previewVirtualEdition: preview,
    createVirtualEdition: fail('disk full'),
  })
  show(client, ReleaseView, { id: 'r1' })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: 'Create edition from catalog' }))
  const dialog = within(screen.getByRole('dialog'))
  await user.click((await dialog.findAllByRole('button', { name: /^Use / }))[0]!)
  await user.click(await dialog.findByLabelText('Set as default edition for this album'))
  await user.click(dialog.getByRole('button', { name: 'Create edition' }))
  expect(await dialog.findByRole('alert')).toHaveTextContent('disk full')
  expect(client.createVirtualEdition.mock.calls[0]?.[1]).toMatchObject({ set_as_default: false })
  await user.click(dialog.getByRole('button', { name: 'Back to the editions' }))
  expect(dialog.getAllByRole('button', { name: /^Use / })).toHaveLength(2)
})
