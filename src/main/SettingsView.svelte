<script lang="ts">
  import { onMount } from 'svelte';
  import { slide } from 'svelte/transition';
  import { call, on, toAppError } from '../lib/api';
  import { app, saveSettings } from '../lib/app.svelte';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Segmented from '../lib/components/Segmented.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import type { AppError, HotkeyStatus, LegacyStatus, Settings, UpdateInfo } from '../lib/types';
  import HotkeyInput from './HotkeyInput.svelte';

  let { confirm }: { confirm?: ConfirmDialog } = $props();

  /** The page waits for its first data, so no group pops in afterwards. */
  let ready = $state(false);
  let hotkey = $state<HotkeyStatus | null>(null);
  let hotkeyError = $state<AppError | null>(null);
  let saveError = $state<AppError | null>(null);
  let legacy = $state<LegacyStatus | null>(null);
  let imported = $state<LegacyStatus | null>(null);
  let importing = $state(false);
  let autostart = $state(false);
  let autostartError = $state<AppError | null>(null);
  let historyCount = $state(0);
  let cleared = $state(false);
  let update = $state<UpdateInfo | null>(null);
  let checking = $state(false);
  let dataError = $state<AppError | null>(null);
  let legacyError = $state<AppError | null>(null);
  let updateError = $state<AppError | null>(null);

  const efforts = ['fast', 'balanced', 'deep'] as const;
  const themes = ['system', 'light', 'dark'] as const;

  async function refreshHotkey() {
    hotkey = await call('get_hotkey_status').catch(() => null);
  }

  async function refreshAutostart() {
    autostart = await call('get_autostart').catch(() => false);
  }

  async function setAutostart(enabled: boolean) {
    autostart = enabled;
    autostartError = null;
    try {
      autostart = await call('set_autostart', { enabled });
    } catch (reason) {
      await refreshAutostart();
      autostartError = toAppError(reason);
    }
  }

  async function refreshCount() {
    historyCount = await call('list_history', { query: '', subject: null, limit: 1, offset: 0 })
      .then((page) => page.total)
      .catch(() => 0);
  }

  async function save(patch: Partial<Settings>) {
    const error = await saveSettings(patch);
    if (patch.hotkey !== undefined) {
      hotkeyError = error;
      await refreshHotkey();
    } else {
      saveError = error;
    }
  }

  /** Providers offers the same import, so the counts can change from there. */
  async function refreshLegacy() {
    const status = await call('get_legacy_status').catch(() => null);
    if (!importing) legacy = status;
  }

  async function importLegacy() {
    importing = true;
    legacyError = null;
    try {
      imported = await call('import_legacy');
      await refreshCount();
    } catch (reason) {
      legacyError = toAppError(reason);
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
    void Promise.all([refreshHotkey(), refreshAutostart(), refreshCount(), refreshLegacy()]).then(() => (ready = true));
    const stop = on('history-changed', () => {
      void refreshCount();
      if (legacy?.available) void refreshLegacy();
    });
    // The shortcut can be re-registered while the window is open.
    const stopSettings = on('settings-changed', () => void refreshHotkey());
    return () => {
      void stop.then((unlisten) => unlisten());
      void stopSettings.then((unlisten) => unlisten());
    };
  });
</script>

{#snippet failure(error: AppError | null)}
  {#if error}<p class="note error-text" role="alert" transition:slide={{ duration: ms(160) }}>{errorText(error.code)}</p>{/if}
{/snippet}

<div class="page">
  <h1>{t('settings')}</h1>
  {#if ready}
    <div class="group">
      <div class="row">
        <span>{t('effort')}</span>
        <Segmented label={t('effort')} value={app.settings.effort} options={efforts.map((value) => ({ value, label: t(value) }))} onchange={(effort) => save({ effort })} />
      </div>
      <div class="row">
        <span>{t('answerOnly')}</span>
        <Switch checked={app.settings.answerOnly} label={t('answerOnly')} onchange={(answerOnly) => save({ answerOnly })} />
      </div>
      <div>
        <div class="row">
          <span>{t('shortcut')}</span>
          <HotkeyInput value={app.settings.hotkey} onrecord={(value) => save({ hotkey: value })} />
        </div>
        {@render failure(hotkeyError)}
        {#if hotkey && !hotkey.registered}
          <p class="note error-text" role="alert">{t('notRegistered', { hotkey: hotkey.hotkey })}</p>
        {/if}
      </div>
      <div>
        <div class="row">
          <span>{t('autostart')}</span>
          <Switch checked={autostart} label={t('autostart')} onchange={setAutostart} />
        </div>
        {@render failure(autostartError)}
      </div>
    </div>

    <div class="group">
      <div class="row">
        <span>{t('theme')}</span>
        <Segmented label={t('theme')} value={app.settings.theme} options={themes.map((value) => ({ value, label: t(value) }))} onchange={(theme) => save({ theme })} />
      </div>
      <div>
        <div class="row">
          <span>{t('language')}</span>
          <Segmented
            label={t('language')}
            value={app.settings.language}
            options={[{ value: 'tr', label: 'Türkçe', lang: 'tr' }, { value: 'en', label: 'English', lang: 'en' }] as const}
            onchange={(language) => save({ language })}
          />
        </div>
        {@render failure(saveError)}
      </div>
    </div>

    {#if legacy && (legacy.available || imported)}
      <div class="group">
        <div>
          <div class="row">
            <span class="label">
              {t('legacy')}
              <span class="meta" role="status">{imported ? t('legacyDone', { keys: imported.keys, solutions: imported.solutions }) : t('legacyFound', { keys: legacy.keys, solutions: legacy.solutions })}</span>
            </span>
            <button type="button" disabled={importing || !!imported} onclick={importLegacy}>{importing ? t('legacyImporting') : t('legacyImport')}</button>
          </div>
          {@render failure(legacyError)}
        </div>
      </div>
    {/if}

    <div class="group">
      <div>
        <div class="row">
          <span class="label">
            {t('historyLabel')}
            <span class="meta" role="status">{cleared && !historyCount ? t('cleared') : ''}</span>
          </span>
          <button type="button" class="danger" disabled={!historyCount} onclick={clearHistory}>{t('clearHistory')}</button>
        </div>
        {@render failure(dataError)}
      </div>
    </div>

    <div class="group">
      <div>
        <div class="row">
          <span class="label">
            {t('version', { version: update?.current ?? __APP_VERSION__ })}
            <span class="meta" role="status">
              {#if update && !checking}{update.newer && update.latest ? t('updateAvailable', { version: update.latest }) : t('upToDate')}{/if}
            </span>
          </span>
          <span class="buttons">
            {#if update?.newer && !checking}<button type="button" class="primary" onclick={openRelease}>{t('openRelease')}</button>{/if}
            <button type="button" disabled={checking} onclick={checkUpdate}>{checking ? t('checking') : t('checkUpdate')}</button>
          </span>
        </div>
        {@render failure(updateError)}
      </div>
    </div>
  {/if}
</div>

<style>
  .page { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; max-width: 688px; margin: 0 auto; padding: 16px 24px 24px; }
  h1 { line-height: 32px; margin-bottom: 4px; }
  .row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 4px 16px; min-height: 46px; padding: 6px 12px 6px 16px; }
  .label { display: grid; }
  .label .meta:empty { display: none; }
  .buttons { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; margin-left: auto; }
  .note { padding: 0 16px 10px; font-size: 12px; }
</style>
