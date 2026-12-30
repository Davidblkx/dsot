import { errorMessage, type DsotClient, type UpdateInfo } from '../client'

const AUTO_CHECK = 'dsot.autoCheckUpdates'
const DISMISSED = 'dsot.dismissedUpdateVersion'

/** New versions of the desktop app. */
export class UpdaterStore {
  autoCheck = $state(localStorage.getItem(AUTO_CHECK) !== 'false')
  dismissedVersion = $state(localStorage.getItem(DISMISSED))
  /** The last answer, which can also be that there is nothing new. */
  update = $state.raw<UpdateInfo | null>(null)
  checking = $state(false)
  installing = $state(false)
  error = $state<string | null>(null)

  /** There is a new version that the user has not dismissed. */
  get announced(): boolean {
    const { update } = this
    return update !== null && update.available && update.version !== this.dismissedVersion
  }

  setAutoCheck(on: boolean): void {
    this.autoCheck = on
    localStorage.setItem(AUTO_CHECK, String(on))
  }

  /** Nobody asked for this, so problems like having no connection are not shown. */
  async checkOnStartup(client: DsotClient): Promise<void> {
    if (!client.capabilities.supportsUpdates || !this.autoCheck) return
    try {
      this.update = await client.checkForUpdate()
    } catch {
      // The settings can check again, and say what is wrong.
    }
  }

  async checkNow(client: DsotClient): Promise<void> {
    if (this.checking || this.installing) return
    this.checking = true
    this.error = null
    try {
      this.update = await client.checkForUpdate()
    } catch (error) {
      this.error = errorMessage(error)
    }
    this.checking = false
  }

  async install(client: DsotClient): Promise<void> {
    if (this.installing) return
    this.installing = true
    this.error = null
    try {
      await client.installUpdate()
      // Still installing: the app is about to restart.
    } catch (error) {
      this.error = errorMessage(error)
      this.installing = false
    }
  }

  dismiss(): void {
    const version = this.update?.version
    if (!version) return
    this.dismissedVersion = version
    localStorage.setItem(DISMISSED, version)
  }
}

export const updater = new UpdaterStore()
