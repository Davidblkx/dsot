import { mount } from 'svelte'

import App from './App.svelte'
import { createClient } from './lib/client'
import { AuthStore } from './lib/stores/auth.svelte'
import './styles/tokens.css'
import './styles/global.css'

const client = await createClient(() => auth.sessionEnded())
const auth = new AuthStore(client)
const target = document.getElementById('app')
if (target) mount(App, { target, props: { client, auth } })
