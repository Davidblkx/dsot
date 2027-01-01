<script lang="ts">
  import type { Config } from '../../lib/client'
  import { providerName } from '../../lib/format'
  import Check from './Check.svelte'
  import SecretField from './SecretField.svelte'
  import Text from './Text.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const KNOWN = ['deezer', 'musicbrainz', 'discogs']
  let chosen = $derived(config.catalog.providers)
  let others = $derived(KNOWN.filter((name) => !chosen.includes(name)))

  function toggle(name: string, isUsed: boolean) {
    config.catalog.providers = isUsed ? [...chosen, name] : chosen.filter((other) => other !== name)
  }

  function up(index: number) {
    const [name] = chosen.slice(index, index + 1)
    const rest = chosen.filter((_, other) => other !== index)
    if (name) config.catalog.providers = rest.toSpliced(index - 1, 0, name)
  }
</script>

<fieldset class="stack tight">
  <legend><h2>Order</h2></legend>
  <p class="muted">Albums are looked up in this order until a catalog matches.</p>
  <ol class="list">
    {#each [...chosen, ...others] as name, index (name)}
      {const isUsed = $derived(index < chosen.length)}
      <li>
        <label class="row grow">
          <input
            type="checkbox"
            checked={isUsed}
            onchange={(event) => toggle(name, event.currentTarget.checked)}
          />
          {providerName(name)}
        </label>
        {#if isUsed && index > 0}
          <button
            class="button small"
            type="button"
            aria-label="Move {providerName(name)} up"
            onclick={() => up(index)}
          >
            Up
          </button>
        {/if}
      </li>
    {/each}
  </ol>
</fieldset>
<Check label="Deezer is allowed" bind:checked={config.catalog.deezer.enabled} />
<Check label="Discogs is allowed" bind:checked={config.catalog.discogs.enabled} />
<div class="fields">
  <SecretField
    label="Discogs token"
    bind:value={config.catalog.discogs.token}
    hint="A free personal access token from discogs.com/settings/developers. Discogs is not used without one. Only your own paired devices get it."
  />
  <Text
    label="MusicBrainz contact"
    bind:value={config.musicbrainz.contact}
    hint="An email address or URL that is sent to MusicBrainz with every request."
  />
  <Text
    label="MusicBrainz server"
    bind:value={config.musicbrainz.base_url}
    placeholder="https://musicbrainz.org"
  />
</div>
