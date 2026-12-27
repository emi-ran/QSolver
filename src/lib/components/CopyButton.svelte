<script lang="ts">
  import { call } from '../api';
  import { t } from '../i18n/index.svelte';

  let { text, quiet = false }: { text: string; quiet?: boolean } = $props();
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  export async function copy() {
    try {
      await call('copy_text', { text });
    } catch {
      return;
    }
    copied = true;
    clearTimeout(timer);
    timer = setTimeout(() => (copied = false), 1400);
  }

  $effect(() => () => clearTimeout(timer));
</script>

<button type="button" class={{ quiet }} onclick={copy}>
  <!-- Both labels share one cell, so the width does not change. -->
  <span class="labels">
    <span class={{ off: copied }} aria-hidden={copied}>{t('copy')}</span>
    <span class={{ off: !copied }} aria-hidden={!copied}>{t('copied')}</span>
  </span>
</button>
<span class="sr-only" role="status">{copied ? t('copied') : ''}</span>

<style>
  .labels { display: grid; }
  .labels span { grid-area: 1 / 1; transition: opacity 120ms; }
  .off { opacity: 0; visibility: hidden; }
</style>
