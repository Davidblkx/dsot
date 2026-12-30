import { errorMessage } from './client'

/** Data that is loaded for a view, and again if it changed. */
export class Loader<Value> {
  value = $state.raw<Value | undefined>()
  error = $state<string | null>(null)
  loading = $state(false)
  private latest = 0

  /** `load` runs at once, and again if what it reads synchronously changes. */
  constructor(private readonly load: () => Promise<Value>) {
    $effect(() => void this.run(load()))
  }

  reload = (): Promise<void> => this.run(this.load())

  private async run(result: Promise<Value>): Promise<void> {
    const run = ++this.latest
    this.loading = true
    try {
      const value = await result
      if (run !== this.latest) return // there is a newer one
      this.value = value
      this.error = null
    } catch (error) {
      if (run !== this.latest) return
      this.error = errorMessage(error)
    }
    this.loading = false
  }
}

/** Something the user started, one at a time. */
export class Action {
  busy = $state(false)
  error = $state<string | null>(null)

  /** Returns whether it worked. */
  run = async (action: () => Promise<unknown>): Promise<boolean> => {
    if (this.busy) return false
    this.busy = true
    this.error = null
    try {
      await action()
      return true
    } catch (error) {
      this.error = errorMessage(error)
      return false
    } finally {
      this.busy = false
    }
  }
}
