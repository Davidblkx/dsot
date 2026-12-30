import '@testing-library/jest-dom/vitest'
import { beforeEach } from 'vitest'

import { router } from '../src/lib/stores/router.svelte'

// jsdom has no modal dialogs.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true
}
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.open = false
}
globalThis.scrollTo = () => {}

beforeEach(() => {
  localStorage.clear()
  router.go('/', { replace: true })
})
