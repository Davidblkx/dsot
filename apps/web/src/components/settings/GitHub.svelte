<script lang="ts">
  import type { Config } from '../../lib/client'
  import SecretField from './SecretField.svelte'
  import Text from './Text.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const labels = {
    get text() {
      return config.github.default_labels.join(',')
    },
    set text(value: string) {
      config.github.default_labels = value === '' ? [] : value.split(',')
    },
  }

  /** Only when done, as this would remove the comma that is typed. */
  function tidy() {
    const names = config.github.default_labels.map((name) => name.trim())
    config.github.default_labels = names.filter(Boolean)
  }
</script>

<h2>Reporting issues</h2>
<p class="muted">
  “Report” creates an issue in this repository. That needs a
  <a
    href="https://github.com/settings/personal-access-tokens/new"
    target="_blank"
    rel="noopener noreferrer"
  >
    fine-grained personal access token
  </a>
  for the repository, with the permission <strong>Issues: Read and write</strong>.
</p>
<div class="fields">
  <SecretField
    label="GitHub token"
    bind:value={config.github.token}
    hint="Only your own paired devices get it, over an encrypted connection."
  />
  <Text
    label="Repository"
    bind:value={config.github.repo}
    required
    placeholder="owner/repo"
    hint="Like Davidblkx/dsot, or its address on github.com."
  />
  <label class="field">
    <span>Labels of every issue</span>
    <input bind:value={labels.text} onchange={tidy} placeholder="None" />
    <span class="muted small">Separated by commas.</span>
  </label>
</div>
