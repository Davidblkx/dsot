const SHOWN_MS = 4000

/** Says for a moment that something worked, where nothing else shows it. */
class Notice {
  text = $state('')
  private timer: ReturnType<typeof setTimeout> | undefined

  show(text: string): void {
    clearTimeout(this.timer)
    this.text = text
    this.timer = setTimeout(() => (this.text = ''), SHOWN_MS)
  }
}

export const notice = new Notice()
