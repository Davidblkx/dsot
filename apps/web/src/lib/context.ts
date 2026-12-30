import { createContext } from 'svelte'

import type { DsotClient } from './client'

export const [useClient, provideClient] = createContext<DsotClient>()
