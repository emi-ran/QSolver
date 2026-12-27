<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { SvelteSet } from 'svelte/reactivity';
  import { slide } from 'svelte/transition';
  import { call, on, toAppError } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Segmented from '../lib/components/Segmented.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import { inOrder, moved, refocus, trackDrag } from '../lib/reorder';
  import type { AppError, Provider, UseMode } from '../lib/types';
  import KeyList from './KeyList.svelte';
  import ProviderForm from './ProviderForm.svelte';

  let { confirm, onmode }: { confirm?: ConfirmDialog; onmode: (mode: UseMode) => void } = $props();

  let providers = $state.raw<Provider[]>([]);
  let order = $state.raw<string[] | null>(null);
  let loaded = $state(false);
  /** Id of the provider being edited, or "new". */
  let editing = $state<string | null>(null);
  const expanded = new SvelteSet<string>();
  let dragging = $state<string | null>(null);
  let error = $state<AppError | null>(null);
  let list = $state<HTMLElement>();
  let stopDrag: (() => void) | undefined;

  const shown = $derived(inOrder(providers, order));
  const modes = $derived((['fixed', 'rotate'] as const).map((value) => ({ value, label: t(value) })));

  async function load() {
    try {
      providers = await call('list_providers');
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

  function summary(provider: Provider) {
    if (skipped(provider)) return t('noOpenKey');
    if (!provider.keys.length) return t('noKey');
    return t('keysSummary', { total: provider.keys.length, on: provider.keys.filter((key) => key.enabled).length });
  }

  async function commit(ids: string[]) {
    await attempt(async () => {
      providers = await call('reorder_providers', { ids });
    });
    order = null;
  }

  function step(event: MouseEvent, id: string, offset: number) {
    const ids = shown.map((provider) => provider.id);
    const next = moved(ids, id, ids.indexOf(id) + offset);
    if (!next) return;
    order = next;
    void refocus(event.currentTarget as HTMLButtonElement, offset);
    void commit(next);
  }

  function startDrag(event: PointerEvent, id: string) {
    if (event.button !== 0 || !list) return;
    const before = shown.map((provider) => provider.id);
    order = before;
    dragging = id;
    stopDrag = trackDrag(
      event,
      list,
      before.indexOf(id),
      (index) => (order = moved(order!, id, index) ?? order),
      () => {
        dragging = null;
        if (order && order.join() !== before.join()) void commit(order);
        else order = null;
      },
    );
  }

  function toggle(provider: Provider, enabled: boolean) {
    replace({ ...provider, enabled });
    const { keys: _, ...input } = provider;
    void attempt(() => call('save_provider', { provider: { ...input, enabled }, apiKey: null }));
  }

  function expand(id: string) {
    if (!expanded.delete(id)) expanded.add(id);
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
  }

  async function saved() {
    editing = null;
    await load();
  }

  onMount(() => {
    // Keyed rows keep their DOM, so a live update leaves open rows, typed text and focus alone.
    const stop = on('providers-changed', (next) => {
      providers = next;
      loaded = true;
    });
    void stop.then(load);
    return () => {
      stopDrag?.();
      void stop.then((unlisten) => unlisten());
    };
  });
</script>

<section>
  <h2>{t('providers')}</h2>
  {#if loaded && !providers.length && !error}<p class="meta">{t('noProviders')}</p>{/if}
  {#if providers.length > 1}
    <div>
      <Segmented label={t('providerMode')} value={app.settings.providerMode} options={modes} onchange={onmode} />
      <p class="meta">{app.settings.providerMode === 'fixed' ? t('fixedHint') : t('rotateHint')}</p>
    </div>
  {/if}
  <ol bind:this={list}>
    {#each shown as provider, index (provider.id)}
      {const open = $derived(expanded.has(provider.id))}
      <li class={{ dragging: dragging === provider.id }} animate:flip={{ duration: ms(160) }}>
        <div class="summary">
          <span class="grip" title={t('drag')} aria-hidden="true" onpointerdown={(event) => startDrag(event, provider.id)}><Icon name="grip" /></span>
          <button type="button" class="info" aria-expanded={open} onclick={() => expand(provider.id)}>
            <span class={['chevron', { open }]}><Icon name="chevron" /></span>
            <span class="words">
              <strong>{provider.name}</strong>
              <span class="meta">{provider.model} · <span class={{ 'error-text': skipped(provider) }}>{summary(provider)}</span></span>
            </span>
          </button>
          <button type="button" class="quiet icon" aria-label={t('moveUp', { name: provider.name })} disabled={index === 0} onclick={(event) => step(event, provider.id, -1)}><Icon name="up" /></button>
          <button type="button" class="quiet icon" aria-label={t('moveDown', { name: provider.name })} disabled={index === shown.length - 1} onclick={(event) => step(event, provider.id, 1)}><Icon name="down" /></button>
          <Switch checked={provider.enabled} label={t('enabled', { name: provider.name })} onchange={(enabled) => toggle(provider, enabled)} />
          <button type="button" class="quiet" aria-expanded={editing === provider.id} onclick={() => (editing = editing === provider.id ? null : provider.id)}>{t('edit')}</button>
          <button type="button" class="quiet danger" onclick={() => remove(provider)}>{t('delete')}</button>
        </div>
        {#if editing === provider.id}
          <div class="form" transition:slide={{ duration: ms(180) }}>
            <ProviderForm {provider} onsaved={saved} oncancel={() => (editing = null)} />
          </div>
        {/if}
        {#if open}
          <div transition:slide={{ duration: ms(180) }}>
            <KeyList {provider} {confirm} onupdated={replace} />
          </div>
        {/if}
      </li>
    {/each}
  </ol>
  {#if error}<p class="error-text" role="alert">{errorText(error.code)}</p>{/if}
  {#if editing === 'new'}
    <div class="new" transition:slide={{ duration: ms(180) }}>
      <ProviderForm provider={null} onsaved={saved} oncancel={() => (editing = null)} />
    </div>
  {:else}
    <div><button type="button" onclick={() => (editing = 'new')}>{t('addProvider')}</button></div>
  {/if}
</section>

<style>
  ol { position: relative; margin: 0; padding: 0; list-style: none; }
  ol:empty { display: none; }
  li { border-bottom: 1px solid var(--line); background: var(--bg); }
  li:first-child { border-top: 1px solid var(--line); }
  li.dragging { background: var(--subtle); }
  .summary { display: flex; align-items: center; gap: 4px; padding: 8px 0; }
  .grip { display: grid; flex: none; place-items: center; width: 24px; height: 32px; color: var(--muted); cursor: grab; touch-action: none; }
  .dragging .grip { cursor: grabbing; }
  .info { flex: 1; min-width: 0; justify-content: flex-start; padding: 0 4px; border: 0; background: transparent; text-align: left; }
  .chevron { display: grid; flex: none; color: var(--muted); transition: transform 180ms; }
  .chevron.open { transform: rotate(90deg); }
  .words { display: grid; min-width: 0; }
  .words > * { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .form { padding-left: 28px; }
  .new { border: 1px solid var(--line); border-radius: 6px; padding: 0 12px; }
</style>
