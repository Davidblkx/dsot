import { render, screen } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { expect, test } from 'vitest'

import App from '../src/App.svelte'
import { ApiClientError, type DsotClient } from '../src/lib/client'
import { AuthStore, phaseOf } from '../src/lib/stores/auth.svelte'
import { fakeClient, health } from './fakes'

const start = (client: DsotClient) => {
  const auth = new AuthStore(client)
  render(App, { client, auth })
  return auth
}
const button = (name: string) => screen.findByRole('button', { name })

test('the state of the server decides what is shown', () => {
  const setup = { setup_required: true, authenticated: false }
  expect(phaseOf(health(setup))).toBe('setup')
  expect(phaseOf(health({ authenticated: false }))).toBe('login')
  expect(phaseOf(health())).toBe('ready')
  expect(phaseOf(health({ auth_required: false, authenticated: false }))).toBe('ready')
  expect(phaseOf(health({ ...setup, mode: 'desktop' }))).toBe('ready')
})

test('the first visitor creates the password and is logged in', async () => {
  let isSetUp = false
  const client = fakeClient({
    health: () => health({ setup_required: !isSetUp, authenticated: isSetUp }),
    setupPassword: () => void (isSetUp = true),
    listArtists: [],
  })
  start(client)
  const user = userEvent.setup()
  const [password, repeated] = [
    await screen.findByLabelText('Password'),
    screen.getByLabelText('Repeat password'),
  ]
  await user.type(password, 'short')
  await user.type(repeated, 'short')
  await user.click(await button('Create password'))
  expect(screen.getByRole('alert')).toHaveTextContent('at least 8')
  await user.type(password, '-but-longer')
  await user.click(await button('Create password'))
  expect(screen.getByRole('alert')).toHaveTextContent('different')
  expect(client.setupPassword).not.toHaveBeenCalled()
  await user.type(repeated, '-but-longer')
  await user.click(await button('Create password'))
  expect(await screen.findByRole('heading', { name: 'Library' })).toBeVisible()
  expect(client.setupPassword).toHaveBeenCalledWith('short-but-longer')
})

test('somebody else was faster to set the password', async () => {
  let isTaken = false
  const client = fakeClient({
    health: () => health({ setup_required: !isTaken, authenticated: false }),
    setupPassword: () => {
      isTaken = true
      throw new ApiClientError(409, 'already_configured', 'a password is set already')
    },
  })
  start(client)
  const user = userEvent.setup()
  await user.type(await screen.findByLabelText('Password'), 'long enough')
  await user.type(screen.getByLabelText('Repeat password'), 'long enough')
  await user.click(await button('Create password'))
  await user.click(await button('Go to the login'))
  expect(await screen.findByRole('heading', { name: 'Log in' })).toBeVisible()
})

test('login, a session that ends, and logout', async () => {
  let isIn = false
  const client = fakeClient({
    health: () => health({ authenticated: isIn }),
    login: (password: string) => {
      if (password !== 'right') throw new ApiClientError(401, 'unauthorized', 'wrong password')
      isIn = true
    },
    logout: () => void (isIn = false),
    listArtists: [],
  })
  const auth = start(client)
  const user = userEvent.setup()
  const login = async (password: string) => {
    await user.type(await screen.findByLabelText('Password'), password)
    await user.click(await button('Log in'))
  }
  await login('wrong')
  expect(await screen.findByRole('alert')).toHaveTextContent('wrong password')
  await login('right')
  await screen.findByRole('heading', { name: 'Library' })
  auth.sessionEnded()
  await login('right')
  await screen.findByRole('heading', { name: 'Library' })
  await user.click(screen.getAllByRole('button', { name: 'Log out' })[0]!)
  expect(await screen.findByRole('heading', { name: 'Log in' })).toBeVisible()
  expect(client.logout).toHaveBeenCalledOnce()
})

test('the desktop app has no login, and an unreachable server can be tried again', async () => {
  let isUp = false
  const client = fakeClient(
    {
      health: () => {
        if (!isUp) throw new Error('unreachable')
        return health({ mode: 'desktop', auth_required: false })
      },
      listArtists: [],
    },
    { mode: 'desktop', supportsAuth: false },
  )
  start(client)
  const retry = await button('Try again')
  isUp = true
  await userEvent.click(retry)
  await screen.findByRole('heading', { name: 'Library' })
  expect(screen.queryByRole('button', { name: 'Log out' })).toBeNull()
})

test('the version is in the sidebar', async () => {
  const answers = (cli_version?: string) => ({
    health: health({ core_version: '1.2.2', ...(cli_version && { cli_version }) }),
    listArtists: [],
  })
  const { unmount } = render(App, startProps(answers('1.2.3')))
  expect(await screen.findByText('v1.2.3')).toBeVisible()
  unmount()
  render(App, startProps(answers()))
  expect(await screen.findByText('v1.2.2')).toBeVisible()
})

function startProps(answers: Record<string, unknown>) {
  const client = fakeClient(answers)
  return { client, auth: new AuthStore(client) }
}
