export type Theme = 'dark' | 'light' | 'system'

const KEY = 'dsot.theme'

function stored(): Theme {
  const value = localStorage.getItem(KEY)
  return value === 'light' || value === 'system' ? value : 'dark'
}

class ThemeStore {
  choice = $state<Theme>(stored())
  private light = $state(false)

  constructor() {
    const query = globalThis.matchMedia?.('(prefers-color-scheme: light)')
    this.light = query?.matches ?? false
    query?.addEventListener('change', (event) => (this.light = event.matches))
  }

  get resolved(): 'dark' | 'light' {
    if (this.choice !== 'system') return this.choice
    return this.light ? 'light' : 'dark'
  }

  set(choice: Theme): void {
    this.choice = choice
    localStorage.setItem(KEY, choice)
  }
}

export const theme = new ThemeStore()
