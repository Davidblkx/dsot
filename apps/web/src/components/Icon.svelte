<script lang="ts" module>
  const PATHS = {
    library: 'M4 19V5m5 14V5m4.5.5 4.5 13M4 5h5v14H4z',
    catalog: 'M12 3v12m0 0-4-4m4 4 4-4M4 19h16',
    inbox: 'M4 13 7 5h10l3 8v6H4zm0 0h5l1.5 3h3L15 13h5',
    storage: 'M4 6h16v5H4zm0 7h16v5H4zM7.5 8.5h.01m-.01 7h.01',
    devices: 'M3 6h13v9H3zm6 9v3m-3 0h6m4-9h5v10h-5z',
    settings: 'M4 7h9m5 0h2M4 17h2m5 0h9M15.5 4.5v5m-7 5v5',
    search: 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13m4.8 11.3L20 20',
    logout: 'M14 4h5v16h-5M4 12h10m0 0-4-4m4 4-4 4',
    report: 'M5 21V4m0 0h14l-3 4.5 3 4.5H5',
    activity: 'M3 12h4l3-8 4 16 3-8h4',
    list: 'M4 6h16M4 12h16M4 18h16',
    grid: 'M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z',
    play: 'M7 4.5v15l12-7.5z',
    pause: 'M8.5 5v14m7-14v14',
    stop: 'M6 6h12v12H6z',
    previous: 'M7 5v14M18 5.5v13L9 12z',
    next: 'M17 5v14M6 5.5v13l9-6.5z',
    loop: 'M17 2.5 20.5 6 17 9.5M20 6H7a3.5 3.5 0 0 0-3.5 3.5V12M7 21.5 3.5 18 7 14.5M4 18h13a3.5 3.5 0 0 0 3.5-3.5V12',
    queue: 'M4 6h16M4 11h16M4 16h7m4-1.5v6l5-3z',
    playlist: 'M4 6h12M4 11h12M4 16h7m6 2.5V8l4 1.5M17 18.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0',
    more: 'M5 12h.01M12 12h.01M19 12h.01',
    up: 'M12 19V5m0 0-6 6m6-6 6 6',
    down: 'M12 5v14m0 0-6-6m6 6 6-6',
    volume: 'M4 9.5v5h4l5 4v-13l-5 4zm12.5-1a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12',
    muted: 'M4 9.5v5h4l5 4v-13l-5 4zm12.5 0 5 5m0-5-5 5',
    menu: 'M4 6h16M4 12h16M4 18h16',
  }
  export type IconName = keyof typeof PATHS
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props()
</script>

<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
  <path d={PATHS[name]} />
</svg>

<style>
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
