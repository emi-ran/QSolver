<script lang="ts">
  // One 16px grid and one stroke width for every icon.
  const paths = {
    close: 'M4 4l8 8M12 4l-8 8',
    back: 'M10 3.5L5.5 8l4.5 4.5',
    chevron: 'M4 6l4 4 4-4',
    plus: 'M8 3v10M3 8h10',
    more: 'M3.5 8h.01M8 8h.01M12.5 8h.01',
    up: 'M8 13V3.5M4 7.5l4-4 4 4',
    down: 'M8 3v9.5M4 8.5l4 4 4-4',
    edit: 'M10.5 2.8l2.7 2.7L6 12.7 2.8 13.2 3.3 10z',
    test: 'M1.5 8h3l2-4.5 3 9 2-4.5h3',
    trash: 'M2.8 4.5h10.4M6 4.5V2.8h4v1.7M4.2 4.5l.6 8.7h6.4l.6-8.7M6.8 7v3.8M9.2 7v3.8',
    search: 'M7 2.8a4.2 4.2 0 1 0 0 8.4a4.2 4.2 0 1 0 0-8.4M10 10l3.2 3.2',
    solutions: 'M2.5 4l1.2 1.2L6 3M2.5 11l1.2 1.2L6 10M8.5 4.2h5M8.5 11.2h5',
    providers: 'M5.2 7.8a3 3 0 1 0 0 6a3 3 0 1 0 0-6M7.4 8.6L13.2 2.8M10.8 5.2l2 2M12.4 3.6l1.6 1.6',
    settings: 'M2.5 4.5h6M11.5 4.5h2M2.5 11.5h2M7.5 11.5h6M10 3v3M6 10v3',
    capture: 'M2.5 5V3.5a1 1 0 0 1 1-1H5M11 2.5h1.5a1 1 0 0 1 1 1V5M13.5 11v1.5a1 1 0 0 1-1 1H11M5 13.5H3.5a1 1 0 0 1-1-1V11',
  };
  let { name }: { name: keyof typeof paths } = $props();
</script>

<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width={name === 'more' ? 2.2 : 1.5} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name]} />
</svg>

<style>
  svg { flex: none; }
</style>
