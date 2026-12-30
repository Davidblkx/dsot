<script lang="ts">
  import type { Component } from 'svelte'

  import type { DsotClient } from '../src/lib/client'
  import { provideClient } from '../src/lib/context'

  interface Props {
    client: DsotClient
    view: Component<Record<string, unknown>>
    props?: Record<string, unknown>
  }
  let { client, view: View, props = {} }: Props = $props()
  // svelte-ignore state_referenced_locally
  provideClient(client)
</script>

<View {...props} />
