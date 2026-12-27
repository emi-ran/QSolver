<script lang="ts">
  import { onMount } from 'svelte';
  import { call, on, toAppError } from '../lib/api';
  import ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import type { AppError } from '../lib/types';
  import History from './History.svelte';
  import SettingsView from './SettingsView.svelte';

  type View = 'history' | 'settings';
  const fromHash = (): View => (location.hash === '#/settings' ? 'settings' : 'history');

  let view = $state<View>(fromHash());
  let captureError = $state<AppError | null>(null);
  let confirm = $state<ConfirmDialog>();

  function show(next: View) {
    view = next;
    captureError = null;
    history.replaceState(null, '', `#/${next}`);
  }

  async function capture() {
    captureError = null;
    try {
      await call('start_capture');
    } catch (reason) {
      captureError = toAppError(reason);
    }
  }

  onMount(() => {
    const stop = on('navigate', show);
    return () => void stop.then((unlisten) => unlisten());
  });
</script>

<svelte:window onhashchange={() => (view = fromHash())} />

<header>
  <nav>
    <button type="button" class="tab" aria-current={view === 'history' ? 'page' : undefined} onclick={() => show('history')}>{t('solutions')}</button>
    <button type="button" class="tab" aria-current={view === 'settings' ? 'page' : undefined} onclick={() => show('settings')}>{t('settings')}</button>
  </nav>
  <span class="status error-text" role="alert">{captureError ? errorText(captureError.code) : ''}</span>
  <button type="button" class="primary" onclick={capture}>{t('select')}</button>
</header>

<!-- History stays mounted so that search, selection and scroll survive a visit to settings. -->
<div hidden={view !== 'history'}>
  <History {confirm} oncapture={capture} active={view === 'history'} />
</div>
{#if view === 'settings'}
  <SettingsView {confirm} />
{/if}

<ConfirmDialog bind:this={confirm} />

<style>
  header {
    position: sticky; top: 0; z-index: 2;
    display: flex; align-items: center; gap: 16px;
    height: 53px; padding: 0 16px;
    background: var(--bg); border-bottom: 1px solid var(--line);
  }
  nav { display: flex; gap: 4px; align-self: stretch; }
  .tab, .tab:hover:not(:disabled), .tab:active:not(:disabled) {
    border: 0; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; color: var(--muted);
  }
  .tab:hover:not(:disabled) { color: var(--ink); }
  .tab[aria-current='page'], .tab[aria-current='page']:hover:not(:disabled) { color: var(--ink); border-bottom-color: var(--ink); font-weight: 600; }
  .tab:focus-visible { outline-offset: -4px; }
  .status { flex: 1; min-width: 0; font-size: 12.5px; }
</style>
