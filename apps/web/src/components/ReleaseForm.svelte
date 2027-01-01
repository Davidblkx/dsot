<script lang="ts">
  import { ALBUM_TYPES } from '../lib/albums'
  import type { Release, ReleaseGroup } from '../lib/client'
  import { useClient } from '../lib/context'
  import { optional } from '../lib/format'
  import FormModal from './FormModal.svelte'

  interface Props {
    artist: string
    groups: ReleaseGroup[]
    onclose: () => void
    onsaved: (release: Release) => unknown
  }
  let { artist, groups, onclose, onsaved }: Props = $props()
  const client = useClient()
  let title = $state('')
  let group = $state('')
  let type = $state('album')
  let date = $state('')
  let format = $state('')
  let label = $state('')
  let barcode = $state('')

  async function save() {
    // Keep the new group for another try if the release is refused.
    if (group === '') {
      const input = { artist_id: artist, title, primary_type: type }
      group = (await client.createReleaseGroup(input)).id
    }
    const release = await client.createRelease({
      release_group_id: group,
      title,
      release_date: optional(date),
      format: optional(format),
      label: optional(label),
      barcode: optional(barcode),
    })
    await onsaved(release)
  }
</script>

<FormModal title="Add album release" {onclose} action={save}>
  <label class="field"><span>Title</span><input bind:value={title} required /></label>
  <div class="fields">
    <label class="field">
      <span>Album</span>
      <select bind:value={group}>
        <option value="">New, with this title</option>
        {#each groups as { id, title } (id)}<option value={id}>{title}</option>{/each}
      </select>
    </label>
    <label class="field">
      <span>Type</span>
      <select bind:value={type} disabled={group !== ''}>
        {#each Object.entries(ALBUM_TYPES) as [value, name] (value)}<option {value}>
            {name}
          </option>{/each}
      </select>
    </label>
    <label class="field">
      <span>Date</span>
      <input
        bind:value={date}
        placeholder="YYYY-MM-DD or YYYY"
        pattern="\d{'{4}'}(-\d\d){'{0,2}'}"
      />
    </label>
    <label class="field"><span>Format</span><input bind:value={format} placeholder="CD" /></label>
    <label class="field"><span>Label</span><input bind:value={label} /></label>
    <label class="field"><span>Barcode</span><input bind:value={barcode} /></label>
  </div>
</FormModal>
