<script lang="ts">
  const paths = {
    close: 'M4 4l8 8M12 4l-8 8',
    up: 'M4 10l4-4 4 4',
    down: 'M4 6l4 4 4-4',
    back: 'M10 3L5 8l5 5',
    chevron: 'M6 3l5 5-5 5',
    test: 'M1.5 8h3l2-4.5 3 9 2-4.5h3',
    trash: 'M2.5 4h11M6 4V2.5h4V4M4 4l.7 9.5h6.6L12 4M6.5 6.5v4.5M9.5 6.5v4.5',
    limited: 'M8 1.8a6.2 6.2 0 1 0 0 12.4a6.2 6.2 0 1 0 0-12.4M8 4.8V8l2.2 1.5',
    invalid: 'M8 1.8a6.2 6.2 0 1 0 0 12.4a6.2 6.2 0 1 0 0-12.4M8 4.8v4M8 11.2h.01',
    grip: 'M6 4h.01M10 4h.01M6 8h.01M10 8h.01M6 12h.01M10 12h.01',
  };
  let { name }: { name: keyof typeof paths } = $props();
</script>

<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width={name === 'grip' ? 2 : 1.5} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name]} />
</svg>
