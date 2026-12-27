<script lang="ts">
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import { call, toAppError } from '../lib/api';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { atTime } from '../lib/format';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import type { AppError, Provider, ProviderInput, ProviderKey, ProviderTest } from '../lib/types';

  let { provider, confirm, onupdated }: {
    provider: Provider;
    confirm?: ConfirmDialog;
    onupdated: (provider: Provider) => void;
  } = $props();

  interface Test { target: string; busy: boolean; result: ProviderTest | null; error: AppError | null }

  let tests = $state.raw<Record<string, Test>>({});
  let error = $state<AppError | null>(null);
  /** Id of the key whose name is being edited. */
  let renaming = $state<string | null>(null);
  let adding = $state(false);
  let saving = $state(false);
  let name = $state('');
  let apiKey = $state('');
  let keyField = $state<HTMLInputElement>();
  let addButton = $state<HTMLButtonElement>();
  const menus = $state<Record<string, Menu | undefined>>({});

  /** A test result belongs to the address and model it was made with. */
  const target = $derived(`${provider.baseUrl}\n${provider.model}`);
  const testOf = (id: string) => (tests[id]?.target === target ? tests[id] : undefined);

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

  function update(key: ProviderKey, patch: { name?: string; enabled?: boolean }) {
    const next = { ...key, ...patch };
    return attempt(() => call('update_key', { providerId: provider.id, keyId: key.id, name: next.name, enabled: next.enabled }));
  }

  function startRename(node: HTMLInputElement) {
    node.select();
    node.focus();
  }

  async function finishRename(field: HTMLInputElement, key: ProviderKey, keep: boolean) {
    if (renaming !== key.id) return;
    const value = field.value.trim();
    const refocus = document.activeElement === field;
    renaming = null;
    if (keep && value && value !== key.name) await update(key, { name: value });
    await tick();
    if (refocus) menus[key.id]?.focus();
  }

  function renameKeys(event: KeyboardEvent, key: ProviderKey) {
    if (event.key !== 'Enter' && event.key !== 'Escape') return;
    event.preventDefault();
    void finishRename(event.currentTarget as HTMLInputElement, key, event.key === 'Enter');
  }

  function move(index: number, offset: number) {
    const before = provider;
    const keys = [...provider.keys];
    keys.splice(index + offset, 0, ...keys.splice(index, 1));
    onupdated({ ...provider, keys });
    void attempt(() => call('reorder_keys', { providerId: before.id, ids: keys.map((key) => key.id) })).then(
      (saved) => saved || onupdated(before),
    );
  }

  function forget(id: string) {
    const { [id]: _, ...rest } = tests;
    tests = rest;
  }

  async function test(key: ProviderKey) {
    const made = target;
    const { keys: _, ...input }: Provider = provider;
    const set = (value: Omit<Test, 'target'>) => (tests = { ...tests, [key.id]: { target: made, ...value } });
    set({ busy: true, result: null, error: null });
    try {
      const result = await call('test_provider', { provider: input satisfies ProviderInput, apiKey: null, keyId: key.id });
      set({ busy: false, result, error: null });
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

  function menu(key: ProviderKey, index: number): MenuItem[] {
    const items: MenuItem[] = [
      { label: t('test'), icon: 'test', run: () => void test(key) },
      { label: t('rename'), icon: 'edit', run: () => (renaming = key.id) },
    ];
    if (index > 0) items.push({ label: t('up'), icon: 'up', run: () => move(index, -1) });
    if (index < provider.keys.length - 1) items.push({ label: t('downMove'), icon: 'down', run: () => move(index, 1) });
    items.push({ label: t('delete'), icon: 'trash', danger: true, run: () => void remove(key) });
    return items;
  }

  async function openAdd() {
    adding = true;
    await tick();
    keyField?.focus({ preventScroll: true });
    keyField?.scrollIntoView({ block: 'nearest' });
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
    if (key.status === 'limited') return key.retryAt ? t('limitedUntil', { time: atTime(key.retryAt) }) : t('limited');
    return key.enabled ? t('ready') : t('off');
  }

  const tone = (key: ProviderKey) => (key.status === 'ready' && !key.enabled ? 'idle' : key.status);
</script>

<div>
  {#if provider.keys.length}
    <ul>
      {#each provider.keys as key, index (key.id)}
        <li animate:flip={{ duration: ms(160) }} transition:slide={{ duration: ms(160) }}>
          <div class="line">
            <span class={['dot', tone(key)]} aria-hidden="true"></span>
            <span class={['who', { off: !key.enabled }]}>
              {#if renaming === key.id}
                <input
                  type="text"
                  value={key.name}
                  aria-label={t('keyNameOf', { name: key.name })}
                  {@attach startRename}
                  onkeydown={(event) => renameKeys(event, key)}
                  onblur={(event) => finishRename(event.currentTarget, key, true)}
                />
              {:else}
                <span class="name">{key.name}</span>
                {#if key.hint}<span class="meta hint">…{key.hint}</span>{/if}
              {/if}
            </span>
            <span class={['state', tone(key)]} role="status">{status(key)}</span>
            <Switch checked={key.enabled} label={t('enabled', { name: key.name })} onchange={(enabled) => update(key, { enabled })} />
            <Menu bind:this={menus[key.id]} label={t('options', { name: key.name })} items={menu(key, index)} />
          </div>
          <div role="status">
            {#if testOf(key.id)}
              {const made = $derived(testOf(key.id)!)}
              <div class="test" transition:slide={{ duration: ms(160) }}>
                <div>
                  {#if made.busy}
                    <p class="meta">{t('testing')}</p>
                  {:else if made.result}
                    <p class={{ 'error-text': !made.result.ok }}>{made.result.ok ? t('connectionOk', { ms: made.result.latencyMs }) : t('connectionFail')}</p>
                    <p class={{ 'error-text': made.result.ok && !made.result.vision }}>
                      {made.result.vision ? t('visionOk') : made.result.ok || made.result.error?.code === 'no_vision' ? t('visionFail') : t('visionUnknown')}
                    </p>
                    {#if made.result.error}<p class="error-text">{errorText(made.result.error.code)} <span class="meta">{made.result.error.message}</span></p>{/if}
                  {:else if made.error}
                    <p class="error-text">{errorText(made.error.code)} <span class="meta">{made.error.message}</span></p>
                  {/if}
                </div>
                <button type="button" class="quiet icon" aria-label={t('close')} title={t('close')} onclick={() => forget(key.id)}><Icon name="close" /></button>
              </div>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  {#if adding}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <form onsubmit={add} onkeydown={addKeys} autocomplete="off" transition:slide={{ duration: ms(160) }}>
      <input type="text" class="key-name" bind:value={name} placeholder={t('keyName')} aria-label={t('keyName')} />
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
      <span class="buttons">
        <button type="submit" class="primary" disabled={saving || !apiKey}>{t('add')}</button>
        <button type="button" onclick={closeAdd}>{t('cancel')}</button>
      </span>
    </form>
  {:else}
    <button type="button" class="quiet add" bind:this={addButton} onclick={openAdd}><Icon name="plus" />{t('addKey')}</button>
  {/if}
  {#if error}<p class="error-text failure" role="alert">{errorText(error.code)}</p>{/if}
</div>

<style>
  ul { margin: 0; padding: 0; list-style: none; }
  li { border-bottom: 1px solid var(--line); }
  .line { display: flex; align-items: center; gap: 12px; min-height: 44px; padding: 4px 8px 4px 16px; }
  .dot { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--ok); }
  .dot.limited { background: var(--warn); }
  .dot.invalid { background: var(--danger); }
  .dot.idle { border: 1.5px solid var(--muted); background: transparent; }
  .who { display: flex; flex: 1; align-items: baseline; gap: 8px; min-width: 0; }
  .who input { height: 28px; max-width: 260px; }
  .name { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .off .name { color: var(--muted); }
  .hint { flex: none; font-variant-numeric: tabular-nums; }
  .state { flex: none; font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .state.limited { color: var(--warn); }
  .state.invalid { color: var(--danger); }
  .test { display: flex; align-items: flex-start; gap: 8px; margin: 0 8px 8px 36px; padding: 4px 0 4px 12px; border-radius: 8px; background: var(--well); font-size: 12px; }
  .test > div { flex: 1; min-width: 0; min-height: 32px; align-content: center; overflow-wrap: anywhere; }
  form { display: flex; flex-wrap: wrap; gap: 8px; padding: 10px 12px 10px 16px; }
  form input.key-name { flex: 1 1 130px; width: auto; min-width: 0; }
  form input[type='password'] { flex: 2 1 170px; width: auto; min-width: 0; }
  .buttons { display: flex; gap: 8px; margin-left: auto; }
  .add { justify-content: flex-start; gap: 10px; width: 100%; height: 40px; padding: 0 16px 0 12px; border: 0; border-radius: 0 0 9px 9px; }
  .add:focus-visible { outline-offset: -2px; }
  .failure { padding: 0 16px 10px; font-size: 12px; }
  @media (forced-colors: active) {
    .dot { forced-color-adjust: none; border: 1px solid CanvasText; }
  }
</style>
