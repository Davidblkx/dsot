import { errorMessage, type DsotClient, type Health } from '../client'

export type AuthPhase = 'loading' | 'setup' | 'login' | 'ready' | 'error'

export function phaseOf(health: Health): AuthPhase {
  if (health.mode === 'desktop' || !health.auth_required || health.authenticated) return 'ready'
  return health.setup_required ? 'setup' : 'login'
}

/** Decides what to show before the interface itself. */
export class AuthStore {
  phase = $state<AuthPhase>('loading')
  health = $state<Health | null>(null)
  error = $state<string | null>(null)

  constructor(private readonly client: DsotClient) {}

  async refresh(): Promise<void> {
    try {
      this.health = await this.client.health()
      this.phase = phaseOf(this.health)
      this.error = null
    } catch (error) {
      this.error = errorMessage(error)
      this.phase = 'error'
    }
  }

  async setup(password: string): Promise<void> {
    await this.client.setupPassword(password)
    await this.refresh()
  }

  async login(password: string): Promise<void> {
    await this.client.login(password)
    await this.refresh()
  }

  async logout(): Promise<void> {
    await this.client.logout()
    this.phase = 'login'
  }

  /** The server does not know the session anymore. */
  sessionEnded(): void {
    if (this.phase === 'ready') this.phase = 'login'
  }
}
