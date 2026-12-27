<script lang="ts">
  import { onMount } from 'svelte';
  import { slide } from 'svelte/transition';
  import { call, on, toAppError } from '../lib/api';
  import { app, applySettings } from '../lib/app.svelte';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Segmented from '../lib/components/Segmented.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import type { AppError, HotkeyStatus, LegacyStatus, Settings, UpdateInfo } from '../lib/types';
  import HotkeyInput from './HotkeyInput.svelte';
  import Providers from './Providers.svelte';

  let { confirm }: { confirm?: ConfirmDialog } = $props();

  let hotkey = $state<HotkeyStatus | null>(null);
  let hotkeyError = $state<AppError | null>(null);
  let saveError = $state<AppError | null>(null);
  let legacy = $state<LegacyStatus | null>(null);
  let imported = $state<LegacyStatus | null>(null);
  let importing = $state(false);
  let historyCount = $state(0);
  let cleared = $state(false);
  let update = $state<UpdateInfo | null>(null);
  let checking = $state(false);
  let dataError = $state<AppError | null>(null);
  let updateError = $state<AppError | null>(null);
  let queue = Promise.resolve();

  const efforts = ['fast', 'balanced', 'deep'] as const;
  const themes = ['system', 'light', 'dark'] as const;

  async function refreshHotkey() {
    hotkey = await call('get_hotkey_status').catch(() => null);
  }

  async function refreshCount() {
    historyCount = await call('list_history', { query: '', subject: null, limit: 1, offset: 0 })
      .then((page) => page.total)
      .catch(() => 0);
  }

  /** Changes apply at once; saves run one after another and a rejected one is undone. */
  function save(patch: Partial<Settings>) {
    const isHotkey = patch.hotkey !== undefined;
    if (!isHotkey) applySettings({ ...app.settings, ...patch });
    queue = queue.then(async () => {
      try {
        applySettings(await call('save_settings', { settings: { ...app.settings, ...patch } }));
        saveError = null;
        if (isHotkey) hotkeyError = null;
      } catch (reason) {
        const error = toAppError(reason);
        if (isHotkey) hotkeyError = error;
        else saveError = error;
        applySettings(await call('get_settings').catch(() => app.settings));
      }
      if (isHotkey) await refreshHotkey();
    });
  }

  async function importLegacy() {
    importing = true;
    dataError = null;
    try {
      imported = await call('import_legacy');
      await refreshCount();
    } catch (reason) {
      dataError = toAppError(reason);
    }
    importing = false;
  }

  async function clearHistory() {
    await refreshCount();
    if (!historyCount || !confirm) return;
    const yes = await confirm.ask({
      title: t('clearTitle'),
      text: t('clearText', { count: historyCount }),
      confirm: t('clearConfirm'),
    });
    if (!yes) return;
    dataError = null;
    try {
      await call('clear_history');
      cleared = true;
      await refreshCount();
    } catch (reason) {
      dataError = toAppError(reason);
    }
  }

  async function checkUpdate() {
    checking = true;
    updateError = null;
    try {
      update = await call('check_update');
    } catch (reason) {
      updateError = toAppError(reason);
    }
    checking = false;
  }

  async function openRelease() {
    try {
      await call('open_release_page');
    } catch (reason) {
      updateError = toAppError(reason);
    }
  }

  onMount(() => {
    void refreshHotkey();
    void refreshCount();
    void call('get_legacy_status')
      .then((status) => (legacy = status))
      .catch(() => {});
    const stop = on('history-changed', () => void refreshCount());
    return () => void stop.then((unlisten) => unlisten());
  });
</script>

<main>
  <Providers {confirm} onmode={(providerMode) => save({ providerMode })} />

  <section>
    <h2>{t('solution')}</h2>
    <Segmented label={t('effort')} value={app.settings.effort} options={efforts.map((value) => ({ value, label: t(value) }))} onchange={(effort) => save({ effort })} />
    <div class="row">
      <span>{t('answerOnly')}</span>
      <Switch checked={app.settings.answerOnly} label={t('answerOnly')} onchange={(answerOnly) => save({ answerOnly })} />
    </div>
  </section>

  <section>
    <h2>{t('shortcut')}</h2>
    <div class="row">
      <span>{t('shortcutLabel')}</span>
      <HotkeyInput value={app.settings.hotkey} onrecord={(value) => save({ hotkey: value })} />
    </div>
    {#if hotkeyError}<p class="error-text" role="alert" transition:slide={{ duration: ms(180) }}>{errorText(hotkeyError.code)}</p>{/if}
    {#if hotkey && !hotkey.registered}
      <p class="error-text" role="alert">{t('notRegistered', { hotkey: hotkey.hotkey })}</p>
    {/if}
  </section>

  <section>
    <h2>{t('appearance')}</h2>
    <Segmented label={t('theme')} value={app.settings.theme} options={themes.map((value) => ({ value, label: t(value) }))} onchange={(theme) => save({ theme })} />
    <Segmented
      label={t('language')}
      value={app.settings.language}
      options={[{ value: 'tr', label: 'Türkçe', lang: 'tr' }, { value: 'en', label: 'English', lang: 'en' }] as const}
      onchange={(language) => save({ language })}
    />
    {#if saveError}<p class="error-text" role="alert">{errorText(saveError.code)}</p>{/if}
  </section>

  {#if legacy?.available}
    <section>
      <h2>{t('legacy')}</h2>
      <div class="row">
        <span role="status">{imported ? t('legacyDone', { keys: imported.keys, solutions: imported.solutions }) : t('legacyFound', { keys: legacy.keys, solutions: legacy.solutions })}</span>
        <button type="button" disabled={importing || !!imported} onclick={importLegacy}>{importing ? t('legacyImporting') : t('legacyImport')}</button>
      </div>
    </section>
  {/if}

  <section>
    <div class="row">
      <span role="status">{cleared && !historyCount ? t('cleared') : ''}</span>
      <button type="button" class="danger" disabled={!historyCount} onclick={clearHistory}>{t('clearHistory')}</button>
    </div>
    {#if dataError}<p class="error-text" role="alert">{errorText(dataError.code)}</p>{/if}
  </section>

  <section>
    <div class="row">
      <span class="meta">{t('version', { version: update?.current ?? __APP_VERSION__ })}</span>
      <button type="button" disabled={checking} onclick={checkUpdate}>{checking ? t('checking') : t('checkUpdate')}</button>
    </div>
    <div role="status">
      {#if update && !checking}
        <div class="row">
          <span>{update.newer && update.latest ? t('updateAvailable', { version: update.latest }) : t('upToDate')}</span>
          {#if update.newer}<button type="button" onclick={openRelease}>{t('openRelease')}</button>{/if}
        </div>
      {/if}
    </div>
    {#if updateError}<p class="error-text" role="alert">{errorText(updateError.code)}</p>{/if}
  </section>
</main>

<style>
  main { max-width: 640px; margin: 0 auto; padding: 24px 24px 32px; }
  section { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; padding: 24px 0; border-bottom: 1px solid var(--line); }
  section:last-child { border-bottom: 0; }
  main > :global(section:first-child) { padding-top: 0; }
  .row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; min-height: 32px; }
</style>
