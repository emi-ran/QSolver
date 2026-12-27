<script lang="ts">
  import { modifiers, shortcut } from '../lib/hotkey';
  import { t } from '../lib/i18n/index.svelte';

  let { value, onrecord }: { value: string; onrecord: (hotkey: string) => void } = $props();

  let recording = $state(false);
  let held = $state('');

  function stop() {
    recording = false;
    held = '';
  }

  function finish(result: string) {
    stop();
    if (result !== value) onrecord(result);
  }

  function onkeydown(event: KeyboardEvent) {
    if (!recording || event.code === 'Tab') return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === 'Escape' && !modifiers(event).length) return stop();
    const result = shortcut(event);
    if (result) finish(result);
    else held = modifiers(event).join('+');
  }

  function onkeyup(event: KeyboardEvent) {
    if (!recording) return;
    event.preventDefault();
    // Windows reports Print Screen only on release.
    const result = event.code === 'PrintScreen' ? shortcut(event) : null;
    if (result) finish(result);
    else held = modifiers(event).join('+');
  }
</script>

<button type="button" class={{ recording }} aria-pressed={recording} onclick={() => (recording = !recording)} onblur={stop} {onkeydown} {onkeyup}>
  {recording ? (held ? `${held}+…` : t('recording')) : value}
</button>

<style>
  button { min-width: 160px; font-variant-numeric: tabular-nums; }
  .recording { border-color: var(--accent); color: var(--accent); }
</style>
