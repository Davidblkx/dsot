<script lang="ts">
  import type { CreatedGitHubIssue, GitHubIssueKind } from '../lib/client'
  import { useClient } from '../lib/context'
  import { Action, Loader } from '../lib/loader.svelte'
  import { router } from '../lib/stores/router.svelte'
  import Loading from './Loading.svelte'
  import Modal from './Modal.svelte'
  import Check from './settings/Check.svelte'

  let { onclose }: { onclose: () => void } = $props()
  const KINDS: { kind: GitHubIssueKind; label: string }[] = [
    { kind: 'none', label: 'None' },
    { kind: 'bug', label: 'Bug' },
    { kind: 'enhancement', label: 'Feature request' },
  ]
  const client = useClient()
  const status = new Loader(() => client.githubStatus())
  const sending = new Action()
  let title = $state('')
  let kind = $state<GitHubIssueKind>('none')
  let description = $state('')
  let attachLogs = $state(false)
  let created = $state<CreatedGitHubIssue | null>(null)
  let isLeaving = $state(false)
  let isDirty = $derived(!created && (title.trim() !== '' || description.trim() !== ''))

  function close() {
    if (sending.busy) return
    if (isDirty) isLeaving = true
    else onclose()
  }

  function openSettings() {
    onclose()
    router.go('/settings?tab=GitHub')
  }

  function send(event: SubmitEvent) {
    event.preventDefault()
    return sending.run(async () => {
      created = await client.createGitHubIssue({
        title,
        description,
        kind,
        context: {
          platform: client.capabilities.mode,
          screen: router.path,
          viewport: `${window.innerWidth}x${window.innerHeight}`,
          client_info: navigator.userAgent,
        },
        attach_logs: attachLogs,
      })
    })
  }

  function again() {
    created = null
    title = ''
    description = ''
    kind = 'none'
    attachLogs = false
  }

  const focus = (element: HTMLElement) => element.focus()
</script>

<Modal title="Report an issue" onclose={close}>
  <Loading of={status}>
    {#snippet children({ configured, repo, log_file_available })}
      {#if !configured}
        <p>
          Reports become issues in the GitHub repository <span class="mono">{repo}</span>. That
          needs a fine-grained personal access token for it, with the permission
          <strong>Issues: Read and write</strong>.
        </p>
        <div class="row">
          <button class="button primary" type="button" onclick={openSettings}>
            Open GitHub settings
          </button>
        </div>
      {:else if created}
        <p class="notice success" role="status">
          Issue #{created.number} was created.
          <a href={created.html_url} target="_blank" rel="noopener noreferrer">Open it on GitHub</a>
        </p>
        <div class="row">
          <button class="button" type="button" onclick={again}>Report another</button>
          <button class="button primary" type="button" onclick={onclose}>Done</button>
        </div>
      {:else}
        <form class="stack tight" onsubmit={send}>
          <label class="field">
            <span>Title</span>
            <input bind:value={title} required maxlength="256" {@attach focus} />
          </label>
          <fieldset class="field">
            <legend>Kind</legend>
            <div class="row">
              {#each KINDS as option (option.kind)}
                <label class="kind">
                  <input type="radio" name="kind" value={option.kind} bind:group={kind} />
                  {option.label}
                </label>
              {/each}
            </div>
          </fieldset>
          <label class="field">
            <span>Description</span>
            <textarea
              rows="7"
              maxlength="50000"
              bind:value={description}
              placeholder="What happened, and what did you expect? Markdown works here."></textarea>
          </label>
          {#if log_file_available}
            <Check
              label="Attach recent logs"
              bind:checked={attachLogs}
              hint="The last 200 lines. Tokens and passwords are removed, but names of files, folders and devices are not."
            />
          {/if}
          <div class="notice small">
            <dl>
              <dt>Repository</dt>
              <dd class="mono">{repo}</dd>
              <dt>Screen</dt>
              <dd class="mono">{router.path}</dd>
            </dl>
            <p class="muted">
              The version of DSOT, the size of the window and the browser are included as well. In a
              public repository, everybody can read the report.
            </p>
          </div>
          {#if sending.error}<p class="notice error" role="alert">{sending.error}</p>{/if}
          {#if isLeaving}
            <div class="notice warning row between" role="alert">
              Discard this report?
              <span class="row">
                <button class="button danger small" type="button" onclick={onclose}>Discard</button>
                <button class="button small" type="button" onclick={() => (isLeaving = false)}>
                  Keep writing
                </button>
              </span>
            </div>
          {/if}
          <div class="row">
            <button class="button primary" disabled={sending.busy || title.trim() === ''}>
              {sending.busy ? 'Sending…' : 'Create issue'}
            </button>
            <button class="button" type="button" disabled={sending.busy} onclick={close}>
              Cancel
            </button>
          </div>
        </form>
      {/if}
    {/snippet}
  </Loading>
</Modal>

<style>
  legend {
    padding: 0;
    font-weight: 550;
  }

  .kind {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 40px;
    padding: 0 var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
    cursor: pointer;
  }

  .kind:has(:checked) {
    border-color: var(--color-accent);
  }

  .kind input {
    width: auto;
    min-height: 0;
    margin: 0;
    accent-color: var(--color-accent);
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0 var(--space-3);
    margin-bottom: var(--space-2);
  }
</style>
