<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import { call, toAppError } from '../lib/api';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Segmented from '../lib/components/Segmented.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { atTime } from '../lib/format';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import { inOrder, moved, refocus, trackDrag } from '../lib/reorder';
  import type { AppError, Provider, ProviderInput, ProviderKey, ProviderTest, UseMode } from '../lib/types';

  let { provider, confirm, onupdated }: {
    provider: Provider;
    confirm?: ConfirmDialog;
    onupdated: (provider: Provider) => void;
  } = $props();

  interface Test { target: string; busy: boolean; result: ProviderTest | null; error: AppError | null }

  let order = $state.raw<string[] | null>(null);
  let dragging = $state<string | null>(null);
  let tests = $state.raw<Record<string, Test>>({});
  let error = $state<AppError | null>(null);
  let adding = $state(false);
  let saving = $state(false);
  let name = $state('');
  let apiKey = $state('');
  let list = $state<HTMLElement>();
  let keyField = $state<HTMLInputElement>();
  let addButton = $state<HTMLButtonElement>();
  let stopDrag: (() => void) | undefined;

  const keys = $derived(inOrder(provider.keys, order));
  /** A test result belongs to the address and model it was made with. */
  const target = $derived(`${provider.baseUrl}\n${provider.model}`);
  const modes = $derived((['fixed', 'rotate'] as const).map((value) => ({ value, label: t(value) })));

  async function attempt(action: () => Promise<Provider>) {
    error = null;
    try {
      onupdated(await action());
      return true;
    } catch (reason) {
      error = toAppError(reason);
      return false;
    }
  }

  function input(): ProviderInput {
    const { keys: _, ...rest } = provider;
    return rest;
  }

  async function setMode(keyMode: UseMode) {
    const before = provider.keyMode;
    onupdated({ ...provider, keyMode });
    const saved = await attempt(() => call('save_provider', { provider: { ...input(), keyMode }, apiKey: null }));
    if (!saved) onupdated({ ...provider, keyMode: before });
  }

  function update(key: ProviderKey, patch: { name?: string; enabled?: boolean }) {
    const next = { ...key, ...patch };
    return attempt(() => call('update_key', { providerId: provider.id, keyId: key.id, name: next.name, enabled: next.enabled }));
  }

  async function rename(event: Event, key: ProviderKey) {
    const field = event.currentTarget as HTMLInputElement;
    const value = field.value.trim();
    if (!value || value === key.name || !(await update(key, { name: value }))) field.value = key.name;
  }

  function nameKeys(event: KeyboardEvent, key: ProviderKey) {
    const field = event.currentTarget as HTMLInputElement;
    if (event.key === 'Enter') field.blur();
    if (event.key === 'Escape') {
      field.value = key.name;
      field.blur();
    }
  }

  async function commit(ids: string[]) {
    await attempt(() => call('reorder_keys', { providerId: provider.id, ids }));
    order = null;
  }

  function step(event: MouseEvent, id: string, offset: number) {
    const ids = keys.map((key) => key.id);
    const next = moved(ids, id, ids.indexOf(id) + offset);
    if (!next) return;
    order = next;
    void refocus(event.currentTarget as HTMLButtonElement, offset);
    void commit(next);
  }

  function startDrag(event: PointerEvent, id: string) {
    if (event.button !== 0 || !list) return;
    const before = keys.map((key) => key.id);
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

  const testOf = (id: string) => (tests[id]?.target === target ? tests[id] : undefined);

  async function test(key: ProviderKey) {
    const made = target;
    const set = (value: Omit<Test, 'target'>) => (tests = { ...tests, [key.id]: { target: made, ...value } });
    set({ busy: true, result: null, error: null });
    try {
      set({ busy: false, result: await call('test_provider', { provider: input(), apiKey: null, keyId: key.id }), error: null });
    } catch (reason) {
      set({ busy: false, result: null, error: toAppError(reason) });
    }
  }

  async function remove(key: ProviderKey) {
    const yes = await confirm?.ask({
      title: t('deleteKey'),
      text: t('deleteKeyText', { name: key.hint ? `${key.name} (…${key.hint})` : key.name }),
      confirm: t('delete'),
    });
    if (!yes) return;
    if (await attempt(() => call('delete_key', { providerId: provider.id, keyId: key.id }))) {
      await tick();
      (addButton ?? keyField)?.focus();
    }
  }

  async function openAdd() {
    adding = true;
    await tick();
    keyField?.focus();
  }

  async function closeAdd() {
    adding = false;
    name = '';
    apiKey = '';
    error = null;
    await tick();
    addButton?.focus();
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (saving || !apiKey) return;
    saving = true;
    if (await attempt(() => call('add_key', { providerId: provider.id, name: name.trim(), apiKey }))) {
      name = '';
      apiKey = '';
      keyField?.focus();
    }
    saving = false;
  }

  function addKeys(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      void closeAdd();
    }
  }

  function status(key: ProviderKey) {
    if (key.status === 'invalid') return t('invalid');
    return key.retryAt ? t('limitedUntil', { time: atTime(key.retryAt) }) : t('limited');
  }

  onMount(() => () => stopDrag?.());
</script>

<div class="keys">
  {#if provider.keys.length > 1}
    <div>
      <Segmented label={t('keyMode')} value={provider.keyMode} options={modes} onchange={setMode} />
      <p class="meta">{provider.keyMode === 'fixed' ? t('fixedHint') : t('rotateHint')}</p>
    </div>
  {/if}

  <ul bind:this={list}>
    {#each keys as key, index (key.id)}
      <li class={{ dragging: dragging === key.id }} animate:flip={{ duration: ms(160) }}>
        <div class="line">
          <span class="grip" title={t('drag')} aria-hidden="true" onpointerdown={(event) => startDrag(event, key.id)}><Icon name="grip" /></span>
          <input
            type="text"
            class="title"
            value={key.name}
            aria-label={t('keyNameOf', { name: key.name })}
            onchange={(event) => rename(event, key)}
            onkeydown={(event) => nameKeys(event, key)}
          />
          <span class="meta hint">{key.hint ? `…${key.hint}` : ''}</span>
          <button type="button" class="quiet icon" aria-label={t('moveUp', { name: key.name })} disabled={index === 0} onclick={(event) => step(event, key.id, -1)}><Icon name="up" /></button>
          <button type="button" class="quiet icon" aria-label={t('moveDown', { name: key.name })} disabled={index === keys.length - 1} onclick={(event) => step(event, key.id, 1)}><Icon name="down" /></button>
          <Switch checked={key.enabled} label={t('enabled', { name: key.name })} onchange={(enabled) => update(key, { enabled })} />
          <button type="button" class="quiet icon" aria-label={t('testKey', { name: key.name })} title={t('test')} disabled={testOf(key.id)?.busy} onclick={() => test(key)}><Icon name="test" /></button>
          <button type="button" class="quiet icon danger" aria-label={t('deleteKeyOf', { name: key.name })} title={t('delete')} onclick={() => remove(key)}><Icon name="trash" /></button>
        </div>
        <div class="below" role="status">
          {#if key.status !== 'ready'}
            <p class={['state', { 'error-text': key.status === 'invalid' }]}><Icon name={key.status} />{status(key)}</p>
          {/if}
          {#if testOf(key.id)?.busy}
            <p class="meta">{t('testing')}</p>
          {:else if testOf(key.id)?.result}
            {const result = $derived(testOf(key.id)!.result!)}
            <p class={{ 'error-text': !result.ok || !result.vision }}>
              {result.ok ? t('connectionOk', { ms: result.latencyMs }) : t('connectionFail')} ·
              {result.vision ? t('visionOk') : result.ok || result.error?.code === 'no_vision' ? t('visionFail') : t('visionUnknown')}
            </p>
            {#if result.error}<p class="error-text">{errorText(result.error.code)} <span class="meta">{result.error.message}</span></p>{/if}
          {:else if testOf(key.id)?.error}
            <p class="error-text">{errorText(testOf(key.id)!.error!.code)} <span class="meta">{testOf(key.id)!.error!.message}</span></p>
          {/if}
        </div>
      </li>
    {/each}
  </ul>

  {#if adding}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <form onsubmit={add} onkeydown={addKeys} autocomplete="off" transition:slide={{ duration: ms(180) }}>
      <input type="text" class="name" bind:value={name} placeholder={t('keyName')} aria-label={t('keyName')} />
      <input
        type="password"
        bind:this={keyField}
        value={apiKey}
        oninput={(event) => {
          apiKey = event.currentTarget.value.trim();
          event.currentTarget.value = apiKey;
        }}
        placeholder={t('apiKey')}
        aria-label={t('apiKey')}
        autocomplete="new-password"
        spellcheck="false"
      />
      <button type="submit" class="primary" disabled={saving || !apiKey}>{t('add')}</button>
      <button type="button" onclick={closeAdd}>{t('cancel')}</button>
    </form>
  {:else}
    <div><button type="button" bind:this={addButton} onclick={openAdd}>{t('addKey')}</button></div>
  {/if}
  {#if error}<p class="error-text" role="alert">{errorText(error.code)}</p>{/if}
</div>

<style>
  .keys { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; padding: 4px 0 12px 28px; }
  ul { position: relative; margin: 0; padding: 0; list-style: none; }
  ul:empty { display: none; }
  li { padding: 4px 0; background: var(--bg); }
  li.dragging { background: var(--subtle); }
  .line { display: flex; align-items: center; gap: 4px; }
  .grip { display: grid; flex: none; place-items: center; width: 24px; height: 32px; color: var(--muted); cursor: grab; touch-action: none; }
  .dragging .grip { cursor: grabbing; }
  /* Reads as text until it is hovered or focused. */
  .line input.title:not(:hover, :focus) { border-color: transparent; }
  .line input.title { flex: 1; min-width: 0; background: transparent; text-overflow: ellipsis; }
  .hint { flex: none; min-width: 48px; font-variant-numeric: tabular-nums; }
  .below { padding-left: 36px; overflow-wrap: anywhere; }
  .state { display: flex; align-items: center; gap: 4px; font-size: 12.5px; }
  form { display: flex; flex-wrap: wrap; gap: 8px; }
  form input.name { flex: 1 1 140px; width: auto; }
  form input[type='password'] { flex: 2 1 200px; width: auto; }
</style>
