import { vi } from 'vitest'

/** jsdom has audio elements that do nothing. */
export class FakeAudio extends EventTarget {
  static last: FakeAudio
  src = ''
  volume = 1
  muted = false
  currentTime = 0
  duration = NaN
  ended = false
  failure: Error | null = null
  play = vi.fn(async () => {
    if (this.failure) throw this.failure
  })
  pause = vi.fn(() => this.tell('pause'))
  load = vi.fn()

  constructor() {
    super()
    FakeAudio.last = this
  }

  hasAttribute = () => this.src !== ''
  removeAttribute = () => (this.src = '')
  tell(event: string, changes: Partial<FakeAudio> = {}) {
    Object.assign(this, changes)
    this.dispatchEvent(new Event(event))
  }
}
