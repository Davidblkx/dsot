import type { DsotClient } from '../client'

/** Number of open entries, for the navigation. */
class InboxCount {
  pending = $state(0)

  async refresh(client: DsotClient): Promise<void> {
    try {
      this.pending = (await client.listInbox('pending')).length
    } catch {
      // Only decoration: the inbox itself shows the problem.
    }
  }
}

export const inboxCount = new InboxCount()
