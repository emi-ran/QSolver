<script lang="ts">
  import { onMount } from 'svelte';
  import { call, on, toAppError } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import type { AppError, View } from '../lib/types';
  import History from './History.svelte';
  import Providers from './Providers.svelte';
  import SettingsView from './SettingsView.svelte';

  const views = [
    { id: 'history', label: 'solutions', icon: 'solutions' },
    { id: 'providers', label: 'providers', icon: 'providers' },
    { id: 'settings', label: 'settings', icon: 'settings' },
  ] as const;
  const fromHash = (): View => views.find((item) => location.hash === `#/${item.id}`)?.id ?? 'history';

  let view = $state<View>(fromHash());
  /** The first view shows without motion; later switches fade in. */
  let switched = $state(false);
  let captureError = $state<AppError | null>(null);
  let confirm = $state<ConfirmDialog>();

  function show(next: View) {
    switched ||= next !== view;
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

<svelte:window onhashchange={() => show(fromHash())} />

<div class="shell">
  <aside>
    <nav aria-label={t('views')}>
      {#each views as item (item.id)}
        <button type="button" class="tab" aria-current={view === item.id ? 'page' : undefined} onclick={() => show(item.id)}>
          <Icon name={item.icon} />{t(item.label)}
        </button>
      {/each}
    </nav>
    <p class="error-text" role="alert">{captureError ? errorText(captureError.code) : ''}</p>
    <button type="button" class="primary capture" onclick={capture}>
      <span class="what"><Icon name="capture" />{t('select')}</span>
      <!-- A long shortcut may only break between keys. -->
      <span class="keys">{#each app.settings.hotkey.split('+') as part, index (index)}{#if index}+<wbr />{/if}{part}{/each}</span>
    </button>
  </aside>

  <main class={{ switched }}>
    <!-- Views stay mounted: search, selection, scroll and half-filled forms survive a switch. -->
    <div class="view" hidden={view !== 'history'}>
      <History {confirm} oncapture={capture} active={view === 'history'} />
    </div>
    <div class="view scroll" hidden={view !== 'providers'}><Providers {confirm} /></div>
    <div class="view scroll" hidden={view !== 'settings'}><SettingsView {confirm} /></div>
  </main>
</div>

<ConfirmDialog bind:this={confirm} />

<style>
  .shell { display: grid; grid-template-columns: 184px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); height: 100vh; }
  aside { display: flex; flex-direction: column; gap: 8px; padding: 12px 8px 8px; background: var(--side); border-right: 1px solid var(--line); }
  nav { display: grid; gap: 2px; }
  .tab { justify-content: flex-start; gap: 10px; height: 34px; padding: 0 10px; border: 0; background: transparent; color: var(--muted); }
  .tab:hover { background: var(--hover); color: var(--ink); }
  .tab[aria-current='page'] { background: var(--active); color: var(--ink); font-weight: 600; }
  .tab:focus-visible { outline-offset: -2px; }
  p { margin-top: auto; padding: 0 4px; font-size: 12px; }
  .capture { flex-direction: column; gap: 0; min-height: 52px; padding: 7px 4px; white-space: normal; }
  .what { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
  .keys { font-size: 11px; font-weight: 400; line-height: 1.4; text-align: center; }
  main { display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); min-height: 0; }
  .view { min-width: 0; min-height: 0; }
  .view[hidden] { display: none; }
  .scroll { overflow-y: auto; scrollbar-gutter: stable; }
  .switched .view { animation: view-in 150ms ease-out; }
  @keyframes view-in { from { opacity: 0; translate: 0 4px; } }
</style>
