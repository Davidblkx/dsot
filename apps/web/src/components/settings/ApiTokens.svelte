<script lang="ts">
  import { useClient } from '../../lib/context'
  import { moment } from '../../lib/format'
  import { Action, Loader } from '../../lib/loader.svelte'
  import Confirm from '../Confirm.svelte'
  import Copy from '../Copy.svelte'
  import Loading from '../Loading.svelte'
  import Modal from '../Modal.svelte'

  const client = useClient()
  const tokens = new Loader(() => client.listTokens())
  const creating = new Action()
  let name = $state('')
  let created = $state<string | null>(null)

  async function create(event: SubmitEvent) {
    event.preventDefault()
    await creating.run(async () => {
      created = (await client.createToken(name)).token
      name = ''
      await tokens.reload()
    })
  }
</script>

<section class="stack tight" aria-label="API tokens">
  <h2>API tokens</h2>
  <p class="muted">For scripts, sent as <code>Authorization: Bearer …</code></p>
  <form class="row" onsubmit={create}>
    <input
      class="grow"
      bind:value={name}
      aria-label="Name of the token"
      placeholder="Name"
      required
    />
    <button class="button" disabled={creating.busy}>Create token</button>
  </form>
  {#if creating.error}<p class="notice error" role="alert">{creating.error}</p>{/if}
  <Loading of={tokens}>
    {#snippet children(all)}
      <ul class="list">
        {#each all as token (token.id)}
          <li>
            <span class="grow">
              {token.name}
              <span class="muted small">
                created {moment(token.created_at_ms)}, used {moment(token.last_used_ms)}
              </span>
            </span>
            <Confirm
              label="Revoke"
              title="Revoke {token.name}?"
              action={async () => {
                await client.revokeToken(token.id)
                await tokens.reload()
              }}
            >
              Whatever uses this token stops working.
            </Confirm>
          </li>
        {:else}
          <li class="muted">No tokens.</li>
        {/each}
      </ul>
    {/snippet}
  </Loading>
</section>
{#if created}
  <Modal title="New API token" onclose={() => (created = null)}>
    <p class="notice warning">Copy the token now. It cannot be shown again.</p>
    <Copy label="Token" text={created} />
  </Modal>
{/if}
