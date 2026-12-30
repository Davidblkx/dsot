<script lang="ts">
  import type { Config } from '../../lib/client'
  import Check from './Check.svelte'
  import SecretField from './SecretField.svelte'
  import Text from './Text.svelte'
  import FolderField from '../FolderField.svelte'

  interface Props {
    config: Config
    /** As it is in use, to tell new volumes. */
    saved: Config
  }
  let { config = $bindable(), saved }: Props = $props()
  const GIB = 1024 ** 3
  /** As in the speed of a connection. */
  const MB = 1_000_000
  const LAYOUT = '{artist}/{album}/{disc}-{track:02} - {title}.{ext}'
  let name = $state('')
  let isValidName = $derived(
    /^[a-z0-9][a-z0-9_-]*$/i.test(name) &&
      !(name in config.storage.local) &&
      !(name in config.storage.s3),
  )

  type Mirrored = { mode: 'read_only' | 'managed'; auto_mirror: boolean }

  /** Read-only storages are never added to. */
  function setMode(volume: Mirrored, mode: Mirrored['mode']) {
    volume.mode = mode
    if (mode === 'read_only') volume.auto_mirror = false
  }

  function addLocal() {
    config.storage.local[name] = {
      path: '',
      priority: 10,
      mode: 'read_only',
      layout: config.storage.local['default']?.layout ?? LAYOUT,
      advertise_to_peers: true,
      no_metadata: false,
      auto_mirror: false,
    }
    name = ''
  }

  function addBucket() {
    config.storage.s3[name] = {
      endpoint: null,
      region: 'us-east-1',
      bucket: '',
      prefix: null,
      priority: 100,
      mode: 'managed',
      path_style: false,
      no_metadata: true,
      auto_mirror: false,
      access_key_id: null,
      secret_access_key: null,
    }
    name = ''
  }
</script>

{#snippet common(volume: Mirrored & { priority: number })}
  <label class="field">
    <span>Priority</span>
    <input type="number" min="0" max="65535" bind:value={volume.priority} required />
    <span class="muted small">Lower is tried first.</span>
  </label>
  <label class="field">
    <span>Mode</span>
    <select bind:value={() => volume.mode, (mode) => setMode(volume, mode)}>
      <option value="read_only">read-only</option>
      <option value="managed">managed: DSOT may add, rename and tag files</option>
    </select>
  </label>
{/snippet}

{#snippet mirror(volume: Mirrored)}
  <Check
    label="Mirror the whole library here"
    bind:checked={volume.auto_mirror}
    disabled={volume.mode !== 'managed'}
    hint={volume.mode === 'managed'
      ? 'Copies every file of all your devices, while DSOT is running.'
      : 'Only managed storages can be mirrored to.'}
  />
{/snippet}

{#snippet heading(name: string, kind: string, isNew: boolean, remove: () => void)}
  <div class="row between">
    <h2>
      {name} <span class="badge">{kind}</span>
      {#if isNew}<span class="badge info">new</span>{/if}
    </h2>
    <button class="button small danger" type="button" aria-label="Remove {name}" onclick={remove}>
      Remove
    </button>
  </div>
{/snippet}

{#each Object.entries(config.storage.local) as [name, volume] (name)}
  <section class="card" aria-label={name}>
    {@render heading(name, 'folder', !(name in saved.storage.local), () => {
      delete config.storage.local[name]
    })}
    <FolderField label="Folder" bind:value={volume.path} required />
    <div class="fields">
      {@render common(volume)}
      <Text label="Layout of new files" bind:value={volume.layout} required />
    </div>
    <Check label="Offer these files to paired devices" bind:checked={volume.advertise_to_peers} />
    <Check
      label="Never write tags into these files"
      bind:checked={volume.no_metadata}
      hint="Always the case for read-only folders."
    />
    {@render mirror(volume)}
  </section>
{/each}
{#each Object.entries(config.storage.s3) as [name, bucket] (name)}
  <section class="card" aria-label={name}>
    {@render heading(name, 'S3', !(name in saved.storage.s3), () => {
      delete config.storage.s3[name]
    })}
    <div class="fields">
      <Text label="Bucket" bind:value={bucket.bucket} required />
      <Text label="Region" bind:value={bucket.region} required />
      <Text label="Endpoint" bind:value={bucket.endpoint} placeholder="AWS" />
      <Text label="Prefix" bind:value={bucket.prefix} placeholder="None" />
      <SecretField label="Access key id" bind:value={bucket.access_key_id} />
      <SecretField label="Secret access key" bind:value={bucket.secret_access_key} />
      {@render common(bucket)}
    </div>
    <Check label="Put the bucket in the path of URLs" bind:checked={bucket.path_style} />
    <Check label="Never write tags into files with a copy here" bind:checked={bucket.no_metadata} />
    {@render mirror(bucket)}
  </section>
{/each}
<section class="card" aria-label="Add storage">
  <h2>Add storage</h2>
  <label class="field">
    <span>Name</span>
    <input bind:value={name} placeholder="Letters, digits, - and _" />
  </label>
  <div class="row">
    <button class="button" type="button" disabled={!isValidName} onclick={addLocal}>
      Add folder
    </button>
    <button class="button" type="button" disabled={!isValidName} onclick={addBucket}>
      Add S3 bucket
    </button>
  </div>
</section>
<label class="field">
  <span>Space for downloads from other devices, in GiB</span>
  <input
    type="number"
    min="0"
    step="any"
    style:max-width="160px"
    required
    bind:value={
      () => Math.round((config.storage.cache_max_bytes / GIB) * 100) / 100,
      (gib) => (config.storage.cache_max_bytes = Math.round((gib ?? 0) * GIB))
    }
  />
</label>
<div class="fields">
  <label class="field">
    <span>Files to mirror at the same time</span>
    <input
      type="number"
      min="1"
      max="8"
      required
      bind:value={config.storage.mirror_max_concurrent}
    />
  </label>
  <label class="field">
    <span>Speed limit for mirroring, in MB/s</span>
    <input
      type="number"
      min="0"
      step="any"
      required
      bind:value={
        () => config.storage.mirror_max_bytes_per_sec / MB,
        (mb) => (config.storage.mirror_max_bytes_per_sec = Math.round((mb ?? 0) * MB))
      }
    />
    <span class="muted small">For all files together. 0 for no limit.</span>
  </label>
</div>
