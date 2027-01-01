<script lang="ts">
  import type { Composer } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional } from '../lib/format'
  import FormModal from './FormModal.svelte'

  interface Props {
    /** To change; a new one if missing. */
    composer?: Composer
    onclose: () => void
    onsaved: (composer: Composer) => unknown
  }
  let { composer, onclose, onsaved }: Props = $props()
  const client = useClient()
  // svelte-ignore state_referenced_locally
  let name = $state(composer?.name ?? '')
  // svelte-ignore state_referenced_locally
  let sortName = $state(composer?.sort_name ?? '')
  // svelte-ignore state_referenced_locally
  let disambiguation = $state(composer?.disambiguation ?? '')

  async function save() {
    const saved = composer
      ? await client.updateComposer(composer.id, { name, sort_name: sortName, disambiguation })
      : await client.createComposer({
          name,
          sort_name: optional(sortName),
          disambiguation: optional(disambiguation),
        })
    await onsaved(saved)
  }
</script>

<FormModal title={composer ? 'Edit composer' : 'Add composer'} {onclose} action={save}>
  <label class="field"><span>Name</span><input bind:value={name} required /></label>
  <label class="field">
    <span>Sort name</span>
    <input bind:value={sortName} placeholder="Chopin, Frédéric" />
  </label>
  <label class="field">
    <span>Disambiguation</span>
    <input bind:value={disambiguation} placeholder="To tell composers with this name apart" />
  </label>
</FormModal>
