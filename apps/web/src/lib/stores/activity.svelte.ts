import { errorMessage, type DsotClient, type TaskInfo } from '../client'

const BUSY_MS = 1_500
const IDLE_MS = 3_000

/** What DSOT is doing, kept up to date while somebody watches. */
class Activity {
  tasks = $state.raw<TaskInfo[]>([])
  error = $state<string | null>(null)
  running = $derived(this.tasks.filter((task) => task.status === 'running'))
  finished = $derived(this.tasks.filter((task) => task.status !== 'running'))
  private latest = 0

  async refresh(client: DsotClient): Promise<void> {
    const run = ++this.latest
    try {
      const tasks = await client.listTasks()
      if (run !== this.latest) return // there is a newer one
      this.tasks = tasks
      this.error = null
    } catch (error) {
      if (run === this.latest) this.error = errorMessage(error)
    }
  }

  /** Ask again and again, more often while there is something to see. */
  watch(client: DsotClient): () => void {
    let timer: ReturnType<typeof setTimeout> | undefined
    let stopped = false
    const next = async () => {
      if (!document.hidden) await this.refresh(client)
      if (!stopped) timer = setTimeout(next, this.running.length > 0 ? BUSY_MS : IDLE_MS)
    }
    void next()
    return () => {
      stopped = true
      clearTimeout(timer)
    }
  }
}

export const activity = new Activity()
