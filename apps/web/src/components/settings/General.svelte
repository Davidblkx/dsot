<script lang="ts">
  import type { Config, LogLevel } from '../../lib/client'
  import Text from './Text.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const LEVELS: LogLevel[] = ['error', 'warn', 'info', 'debug', 'trace']
</script>

<div class="fields">
  <Text
    label="Device name"
    bind:value={config.device.name}
    required
    hint="What your other devices call this one."
  />
  <Text
    label="Data folder"
    bind:value={config.data_dir}
    required
    hint="Existing data is not moved."
  />
  <label class="field">
    <span>Log level</span>
    <select bind:value={config.log.level}>
      {#each LEVELS as level (level)}<option>{level}</option>{/each}
    </select>
  </label>
  <Text
    label="Log file"
    bind:value={config.log.file}
    placeholder="Only the console"
    hint="Logs are also written to this file."
  />
</div>
