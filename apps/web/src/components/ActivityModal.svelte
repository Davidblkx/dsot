<script lang="ts">
  import { onMount } from 'svelte'

  import type { TaskInfo, TaskStatus } from '../lib/client'
  import { useClient } from '../lib/context'
  import { bytes, duration, moment } from '../lib/format'
  import { Action } from '../lib/loader.svelte'
  import { activity } from '../lib/stores/activity.svelte'
  import Modal from './Modal.svelte'

  let { onclose }: { onclose: () => void } = $props()
  const client = useClient()
  const changing = new Action()
  const BADGES: Record<TaskStatus, string> = {
    running: 'info',
    completed: 'success',
    failed: 'error',
    cancelled: 'warning',
  }
  let now = $state(Date.now())

  onMount(() => {
    void activity.refresh(client)
    const timer = setInterval(() => (now = Date.now()), 1_000)
    return () => clearInterval(timer)
  })

  function facts(task: TaskInfo): string {
    const count = task.total === null ? `${task.completed}` : `${task.completed} / ${task.total}`
    const size = task.bytes_transferred === null ? [] : [bytes(task.bytes_transferred)]
    const elapsed = Math.max(0, (task.finished_at_ms ?? now) - task.started_at_ms)
    return [`${count} ${task.unit}`, ...size, duration(elapsed)].join(' · ')
  }

  const change = (action: () => Promise<unknown>) =>
    changing.run(async () => {
      await action()
      await activity.refresh(client)
    })
</script>

<Modal title="Activity" {onclose}>
  {#if activity.error}<p class="notice error" role="alert">{activity.error}</p>{/if}
  {#if changing.error}<p class="notice error" role="alert">{changing.error}</p>{/if}
  {#if activity.tasks.length === 0 && !activity.error}
    <p class="muted">
      Nothing happened since DSOT was started. Scans, imports, syncs and mirroring show up here.
    </p>
  {/if}
  {#if activity.running.length > 0}
    <section class="stack tight" aria-label="Running">
      <h3>Running</h3>
      {#each activity.running as task (task.id)}
        <article class="card" aria-label={task.title}>
          <div class="row between">
            <strong>{task.title}</strong>
            <button
              class="button small"
              disabled={!task.cancellable || changing.busy}
              onclick={() => change(() => client.cancelTask(task.id))}
            >
              {task.cancellable ? 'Cancel' : 'Stopping…'}
            </button>
          </div>
          <!-- Without a value it only shows that something is going on. -->
          {#if task.total}
            <progress aria-label="Progress" max={task.total} value={task.completed}></progress>
          {:else}
            <progress aria-label="Progress"></progress>
          {/if}
          <p class="small">{facts(task)}</p>
          {#if task.detail}<p class="muted small">{task.detail}</p>{/if}
        </article>
      {/each}
    </section>
  {/if}
  {#if activity.finished.length > 0}
    <section class="stack tight" aria-label="Recent">
      <div class="row between">
        <h3>Recent</h3>
        <button
          class="button small"
          disabled={changing.busy}
          onclick={() => change(() => client.clearFinishedTasks())}
        >
          Clear finished
        </button>
      </div>
      <ul class="list">
        {#each activity.finished as task (task.id)}
          <li>
            <div class="grow">
              <strong>{task.title}</strong>
              <span class="badge {BADGES[task.status]}">{task.status}</span>
              <p class="muted small">{moment(task.finished_at_ms)} · {facts(task)}</p>
              {#if task.detail}<p class="muted small">{task.detail}</p>{/if}
              {#if task.error}<p class="error small">{task.error}</p>{/if}
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</Modal>

<style>
  h3 {
    font-size: var(--font-size-sm);
  }

  progress {
    width: 100%;
    accent-color: var(--color-accent);
  }

  p {
    overflow-wrap: anywhere;
  }

  .error {
    color: var(--color-error);
  }
</style>
