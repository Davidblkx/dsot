<script lang="ts">
  let { title }: { title: string } = $props()
</script>

<div class="card">
  <h2>{title}</h2>
  <p class="muted">
    Import a folder of music under <a href="/storage">Storage</a>, find releases in the
    <a href="/catalog">Catalog</a>, or pair another device under
    <a href="/devices">Devices</a>.
  </p>
</div>
