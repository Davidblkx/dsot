<script lang="ts">
  let { text, label }: { text: string; label: string } = $props()
  let copied = $state(false)
  let area: HTMLTextAreaElement

  async function copy() {
    try {
      await navigator.clipboard.writeText(text)
      copied = true
    } catch {
      area.focus()
      area.select() // without HTTPS, browsers only let the user copy
    }
  }
</script>

<label class="field">
  <span>{label}</span>
  <textarea bind:this={area} class="mono" readonly rows="3" value={text}></textarea>
</label>
<div class="row">
  <button class="button" type="button" onclick={copy}>{copied ? 'Copied' : 'Copy'}</button>
</div>
