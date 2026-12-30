/** The address of the page, for links within the interface. */
class Router {
  private url = $state(new URL(location.href))

  constructor() {
    addEventListener('popstate', () => (this.url = new URL(location.href)))
  }

  get path(): string {
    return this.url.pathname
  }

  /** The parts of the path, like `['artists', '<id>']`. */
  get segments(): string[] {
    return this.path.split('/').filter(Boolean).map(decodeURIComponent)
  }

  query(name: string): string {
    return this.url.searchParams.get(name) ?? ''
  }

  go(target: string, options: { replace?: boolean } = {}): void {
    if (options.replace) history.replaceState(null, '', target)
    else history.pushState(null, '', target)
    this.url = new URL(location.href)
  }

  /** Handle clicks on links to other pages without loading them. */
  onclick = (event: MouseEvent): void => {
    if (event.defaultPrevented || event.button !== 0) return
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    const link = (event.target as Element | null)?.closest?.('a')
    if (!link || link.origin !== location.origin || link.target || link.download) return
    event.preventDefault()
    this.go(link.pathname + link.search)
    scrollTo?.({ top: 0 })
  }
}

export const router = new Router()
