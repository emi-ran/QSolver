<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import { call, on, toAppError } from '../lib/api';
  import { app, saveSettings } from '../lib/app.svelte';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import Segmented from '../lib/components/Segmented.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import type { AppError, LegacyStatus, Provider, UseMode } from '../lib/types';
  import KeyList from './KeyList.svelte';
  import ProviderForm from './ProviderForm.svelte';

  let { confirm }: { confirm?: ConfirmDialog } = $props();

  let providers = $state.raw<Provider[]>([]);
  let loaded = $state(false);
  /** Id of the provider being edited, or "new". */
  let editing = $state<string | null>(null);
  let error = $state<AppError | null>(null);
  let modeError = $state<AppError | null>(null);
  /** Keys and solutions of QSolver 1, offered while there is no provider yet. */
  let legacy = $state<LegacyStatus | null>(null);
  let importing = $state(false);
  let legacyError = $state<AppError | null>(null);
  let addButton = $state<HTMLButtonElement>();

  const modes = $derived((['fixed', 'rotate'] as const).map((value) => ({ value, label: t(value) })));

  async function load() {
    try {
      const list = await call('list_providers');
      if (!list.length) legacy = await call('get_legacy_status').catch(() => null);
      providers = list;
      error = null;
    } catch (reason) {
      error = toAppError(reason);
    }
    loaded = true;
  }

  async function attempt(action: () => Promise<unknown>) {
    error = null;
    try {
      await action();
    } catch (reason) {
      const failure = toAppError(reason);
      await load();
      error = failure;
    }
  }

  const replace = (next: Provider) => (providers = providers.map((item) => (item.id === next.id ? next : item)));

  /** A provider without an enabled key is skipped, except a custom endpoint that has no key at all. */
  const skipped = (provider: Provider) =>
    !provider.keys.some((key) => key.enabled) && (provider.kind === 'gemini' || provider.keys.length > 0);

  async function setMode(providerMode: UseMode) {
    modeError = await saveSettings({ providerMode });
  }

  function move(index: number, offset: number) {
    const next = [...providers];
    next.splice(index + offset, 0, ...next.splice(index, 1));
    providers = next;
    void attempt(async () => {
      providers = await call('reorder_providers', { ids: next.map((provider) => provider.id) });
    });
  }

  function toggle(provider: Provider, enabled: boolean) {
    replace({ ...provider, enabled });
    const { keys: _, ...input } = provider;
    void attempt(() => call('save_provider', { provider: { ...input, enabled }, apiKey: null }));
  }

  async function remove(provider: Provider) {
    const yes = await confirm?.ask({
      title: t('deleteProvider'),
      text: t('deleteProviderText', { name: provider.name }),
      confirm: t('delete'),
    });
    if (!yes) return;
    await attempt(async () => {
      await call('delete_provider', { id: provider.id });
      providers = providers.filter((item) => item.id !== provider.id);
    });
    await tick();
    addButton?.focus();
  }

  function menu(provider: Provider, index: number): MenuItem[] {
    const items: MenuItem[] = [{ label: t('edit'), icon: 'edit', run: () => (editing = provider.id) }];
    if (index > 0) items.push({ label: t('up'), icon: 'up', run: () => move(index, -1) });
    if (index < providers.length - 1) items.push({ label: t('downMove'), icon: 'down', run: () => move(index, 1) });
    items.push({ label: t('delete'), icon: 'trash', danger: true, run: () => void remove(provider) });
    return items;
  }

  async function importLegacy() {
    importing = true;
    legacyError = null;
    try {
      await call('import_legacy');
      await load();
    } catch (reason) {
      legacyError = toAppError(reason);
    }
    importing = false;
  }

  async function close() {
    const id = editing;
    editing = null;
    await tick();
    if (id === 'new') addButton?.focus();
  }

  async function saved() {
    await close();
    await load();
  }

  onMount(() => {
    // Keyed rows keep their DOM, so a live update leaves typed text and focus alone.
    const stop = on('providers-changed', (next) => {
      providers = next;
      loaded = true;
    });
    void stop.then(load);
    return () => void stop.then((unlisten) => unlisten());
  });
</script>

<div class="page">
  <header>
    <h1>{t('providers')}</h1>
    {#if providers.length}
      <button type="button" class="add" bind:this={addButton} disabled={editing === 'new'} onclick={() => (editing = 'new')}>
        <Icon name="plus" />{t('addProvider')}
      </button>
    {/if}
  </header>

  {#if error}<p class="error-text block" role="alert">{errorText(error.code)}</p>{/if}

  {#if editing === 'new'}
    <div class="block" transition:slide={{ duration: ms(180) }}>
      <div class="group"><ProviderForm provider={null} onsaved={saved} oncancel={close} /></div>
    </div>
  {/if}

  {#if loaded}
    {#if providers.length > 1}
      <div class="block" transition:slide={{ duration: ms(180) }}>
        <div class="group">
          <div class="mode">
            <span class="words">
              {t('providerOrder')}
              <span class="meta">{app.settings.providerMode === 'fixed' ? t('fixedHint') : t('rotateHint')}</span>
            </span>
            <Segmented label={t('providerMode')} value={app.settings.providerMode} options={modes} onchange={setMode} />
          </div>
        </div>
        {#if modeError}<p class="error-text" role="alert">{errorText(modeError.code)}</p>{/if}
      </div>
    {/if}

    {#each providers as provider, index (provider.id)}
      <section class="block" aria-label={provider.name} animate:flip={{ duration: ms(180) }} transition:slide={{ duration: ms(180) }}>
        <div class="group">
          <div class="head">
            <span class={['words', { off: !provider.enabled }]}>
              <h2>{provider.name}</h2>
              <span class="meta model">
                {provider.model}{#if skipped(provider)}<span class="error-text"> · {t('noOpenKey')}</span>{/if}
              </span>
            </span>
            {#if provider.keys.length > 1}
              <Segmented
                label={t('keyMode')}
                title={provider.keyMode === 'fixed' ? t('fixedHint') : t('rotateHint')}
                value={provider.keyMode}
                options={modes}
                onchange={(keyMode) => {
                  const { keys: _, ...input } = provider;
                  replace({ ...provider, keyMode });
                  void attempt(() => call('save_provider', { provider: { ...input, keyMode }, apiKey: null }));
                }}
              />
            {/if}
            <Switch checked={provider.enabled} label={t('enabled', { name: provider.name })} onchange={(enabled) => toggle(provider, enabled)} />
            <Menu label={t('options', { name: provider.name })} items={menu(provider, index)} />
          </div>
          {#if editing === provider.id}
            <div transition:slide={{ duration: ms(180) }}>
              <ProviderForm {provider} onsaved={saved} oncancel={close} />
            </div>
          {/if}
          <KeyList {provider} {confirm} onupdated={replace} />
        </div>
      </section>
    {/each}

    {#if !providers.length && editing !== 'new' && !error}
      <div class="empty">
        <span class="glyph"><Icon name="providers" /></span>
        <p>{t('noProviders')}</p>
        <button type="button" class="primary" bind:this={addButton} onclick={() => (editing = 'new')}><Icon name="plus" />{t('addProvider')}</button>
        {#if legacy?.available}
          <div class="legacy">
            <p>{t('legacyFound', { keys: legacy.keys, solutions: legacy.solutions })}</p>
            <button type="button" disabled={importing} onclick={importLegacy}>{importing ? t('legacyImporting') : t('legacyImport')}</button>
            {#if legacyError}<p class="error-text" role="alert">{errorText(legacyError.code)}</p>{/if}
          </div>
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  /* Spacing is padding inside each block, so that a sliding block does not jump at the end. */
  .page { max-width: 688px; margin: 0 auto; padding: 16px 24px 24px; }
  header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; min-height: 32px; margin-bottom: 16px; }
  .add { padding-left: 10px; }
  .block { padding-bottom: 12px; }
  .mode, .head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; min-height: 52px; padding: 8px 8px 8px 16px; }
  .mode { padding-right: 12px; }
  .words { display: grid; flex: 1 1 140px; min-width: 0; }
  h2 { font-size: 13.5px; }
  h2, .model { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .off h2, .off .model { color: var(--muted); }
  .empty { display: grid; justify-items: center; gap: 12px; padding: 88px 0; color: var(--muted); }
  .legacy { display: grid; justify-items: center; gap: 8px; margin-top: 20px; }
  .glyph { display: grid; place-items: center; width: 48px; height: 48px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
</style>
