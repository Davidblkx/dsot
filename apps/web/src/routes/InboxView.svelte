<script lang="ts">
  import Loading from '../components/Loading.svelte'
  import type { InboxEntry, InboxKind, InboxStatus } from '../lib/client'
  import { useClient } from '../lib/context'
  import { Action, Loader } from '../lib/loader.svelte'
  import { inboxCount } from '../lib/stores/inbox.svelte'
  import { router } from '../lib/stores/router.svelte'
  import InboxCard from '../components/InboxCard.svelte'

  const TABS: { status: InboxStatus | 'all'; label: string }[] = [
    { status: 'pending', label: 'Pending' },
    { status: 'resolved', label: 'Resolved' },
    { status: 'failed', label: 'Failed' },
    { status: 'all', label: 'All' },
  ]
  const KINDS: InboxKind[] = ['note', 'link', 'artist', 'release', 'track']
  const client = useClient()
  let status = $derived(
    TABS.find((tab) => tab.status === router.query('status'))?.status ?? 'pending',
  )
  const items = new Loader(() => client.listInbox(status === 'all' ? undefined : status))
  const adding = new Action()
  let kind = $state<InboxKind>('note')
  let content = $state('')

  async function changed() {
    await Promise.all([items.reload(), inboxCount.refresh(client)])
  }

  async function add(event: SubmitEvent) {
    event.preventDefault()
    await adding.run(async () => {
      await client.createInboxItem(kind, content)
      content = ''
      await changed()
    })
  }
  const key = (item: InboxEntry) => item.id
</script>

<h1>Inbox</h1>
<form class="row" onsubmit={add}>
  <select bind:value={kind} aria-label="Kind" style:width="auto">
    {#each KINDS as name (name)}<option>{name}</option>{/each}
  </select>
  <input
    class="grow"
    bind:value={content}
    aria-label="New entry"
    placeholder="Something to look at later"
    required
  />
  <button class="button" disabled={adding.busy}>Add</button>
</form>
{#if adding.error}<p class="notice error" role="alert">{adding.error}</p>{/if}
<div class="tabs" role="tablist">
  {#each TABS as tab (tab.status)}
    <button
      role="tab"
      aria-selected={tab.status === status}
      onclick={() => router.go(`/inbox?status=${tab.status}`, { replace: true })}
    >
      {tab.label}
    </button>
  {/each}
</div>
<Loading of={items}>
  {#snippet children(all)}
    <ul class="stack tight">
      {#each all as item (key(item))}
        <li><InboxCard {item} onchange={changed} /></li>
      {:else}
        <li class="muted">
          {status === 'pending' ? 'Nothing is waiting for you.' : 'Nothing here.'}
        </li>
      {/each}
    </ul>
  {/snippet}
</Loading>
