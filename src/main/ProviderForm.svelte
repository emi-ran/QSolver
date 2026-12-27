<script lang="ts">
  import { slide } from 'svelte/transition';
  import { tick, untrack } from 'svelte';
  import { call, toAppError } from '../lib/api';
  import ComboBox from '../lib/components/ComboBox.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Segmented from '../lib/components/Segmented.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import { isExposedHttp } from '../lib/net';
  import type { AppError, Provider, ProviderInput, ProviderKind, ProviderTest } from '../lib/types';

  let { provider, onsaved, oncancel }: { provider: Provider | null; onsaved: () => void; oncancel: () => void } = $props();

  const GEMINI_URL = 'https://generativelanguage.googleapis.com/v1beta';
  const uid = $props.id();

  // The form keeps its own copy; later list reloads must not overwrite what is being typed.
  const initial = untrack(() => provider);
  let kind = $state<ProviderKind>(initial?.kind ?? 'gemini');
  let name = $state(initial?.name ?? '');
  let baseUrl = $state(initial?.baseUrl ?? GEMINI_URL);
  let model = $state(initial?.model ?? 'gemini-helium');
  let apiKey = $state('');
  let advanced = $state(false);
  let models = $state.raw<string[] | null>(null);
  let result = $state.raw<ProviderTest | null>(null);
  let busy = $state<'models' | 'test' | 'save' | null>(null);
  let error = $state<AppError | null>(null);
  let modelField = $state<ComboBox>();
  let revision = 0;

  const defaultName = $derived(kind === 'gemini' ? 'Gemini' : t('custom'));

  function input(): ProviderInput {
    return {
      id: initial?.id ?? null,
      kind,
      name: name.trim() || defaultName,
      baseUrl: baseUrl.trim() || (kind === 'gemini' ? GEMINI_URL : ''),
      model: model.trim(),
      enabled: provider?.enabled ?? true,
      keyMode: provider?.keyMode ?? 'fixed',
    };
  }

  // An existing provider's keys are managed in its key list; the empty value means the first enabled one.
  const key = () => apiKey.trim() || null;

  /** Results belong to the values that produced them. */
  function changed() {
    revision++;
    result = null;
    error = null;
  }

  function changeKind(next: ProviderKind) {
    kind = next;
    baseUrl = next === 'gemini' ? GEMINI_URL : '';
    model = next === 'gemini' ? 'gemini-helium' : '';
    models = null;
    changed();
  }

  async function run(action: 'models' | 'test' | 'save') {
    const started = revision;
    busy = action;
    error = null;
    if (action === 'test') result = null;
    try {
      const args = { provider: input(), apiKey: key() };
      if (action === 'models') {
        const found = await call('list_models', { ...args, keyId: null });
        if (started === revision) {
          models = found;
          await tick();
          // The disabled button has dropped the focus; anywhere else means the user has moved on.
          if (document.activeElement === document.body) void modelField?.show();
        }
      } else if (action === 'test') {
        const tested = await call('test_provider', { ...args, keyId: null });
        if (started === revision) result = tested;
      } else {
        await call('save_provider', args);
        apiKey = '';
        onsaved();
      }
    } catch (reason) {
      if (started === revision) error = toAppError(reason);
    }
    busy = null;
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void run('save');
  }
</script>

<form onsubmit={submit} oninput={changed} autocomplete="off">
  {#if !initial}
    <div>
      <Segmented
        label={t('providerType')}
        value={kind}
        options={[{ value: 'gemini', label: 'Gemini' }, { value: 'openai', label: t('customLong') }] as const}
        onchange={changeKind}
      />
    </div>
  {/if}

  <label>{t('name')}<input type="text" bind:value={name} placeholder={defaultName} {@attach (node) => node.focus()} /></label>

  {#if kind === 'gemini'}
    <div><button type="button" class="quiet advanced" aria-expanded={advanced} onclick={() => (advanced = !advanced)}>{t('advanced')}<Icon name="chevron" /></button></div>
  {/if}
  {#if kind === 'openai' || advanced}
    <div class="field" transition:slide={{ duration: ms(180) }}>
      <label for="{uid}-url">{t('baseUrl')}</label>
      <input id="{uid}-url" type="url" bind:value={baseUrl} required={kind === 'openai'} spellcheck="false" />
      {#if isExposedHttp(baseUrl)}<p class="error-text" role="alert">{t('httpWarning')}</p>{/if}
      {#if kind === 'openai'}<p class="meta">{t('sentNotice')}</p>{/if}
    </div>
  {/if}

  {#if !initial}
    <label>
      {t('apiKey')}
      <input type="password" value={apiKey} oninput={(event) => (apiKey = event.currentTarget.value.trim())} required={kind === 'gemini'} autocomplete="new-password" spellcheck="false" />
    </label>
  {/if}

  <div class="field">
    <!-- Beside the label, where the open list does not cover it and nothing moves. -->
    <div class="top">
      <label for="{uid}-model">{t('modelName')}</label>
      <span role="status">{models ? t('modelsFound', { count: models.length }) : ''}</span>
    </div>
    <div class="inline">
      <ComboBox id="{uid}-model" bind:this={modelField} bind:value={model} options={models ?? []} onpick={changed} />
      <button type="button" disabled={busy !== null} onclick={() => run('models')}>{busy === 'models' ? t('fetching') : t('fetchModels')}</button>
    </div>
  </div>

  <div class="buttons">
    <button type="button" disabled={busy !== null} onclick={() => run('test')}>{busy === 'test' ? t('testing') : t('test')}</button>
    <span class="spacer"></span>
    <button type="button" onclick={oncancel}>{t('cancel')}</button>
    <button type="submit" class="primary" disabled={busy !== null}>{t('save')}</button>
  </div>

  <div role="status">
    {#if result}
      <p class={{ 'error-text': !result.ok }}>{result.ok ? t('connectionOk', { ms: result.latencyMs }) : t('connectionFail')}</p>
      <p class={{ 'error-text': result.ok && !result.vision }}>{result.vision ? t('visionOk') : result.ok || result.error?.code === 'no_vision' ? t('visionFail') : t('visionUnknown')}</p>
      {#if result.error}
        <p class="error-text">{errorText(result.error.code)}</p>
        {#if result.error.message}<p class="meta">{result.error.message}</p>{/if}
      {/if}
    {/if}
  </div>
  {#if error}
    <div role="alert">
      <p class="error-text">{errorText(error.code)}</p>
      {#if error.message}<p class="meta">{error.message}</p>{/if}
    </div>
  {/if}
</form>

<style>
  form { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; padding: 16px; }
  label, .field { display: grid; gap: 4px; font-size: 12px; color: var(--muted); }
  input { font-size: 13.5px; color: var(--ink); }
  .field p { font-size: 12px; }
  .field p:empty { display: none; }
  .advanced { margin-left: -8px; gap: 4px; }
  .advanced :global(svg) { transition: rotate 160ms; }
  .advanced[aria-expanded='true'] :global(svg) { rotate: 180deg; }
  .top { display: flex; justify-content: space-between; gap: 8px; }
  .inline { display: flex; gap: 8px; }
  .inline > button { font-size: 13.5px; color: var(--ink); }
  .buttons { display: flex; flex-wrap: wrap; gap: 8px; }
  .spacer { flex: 1; }
  p { overflow-wrap: anywhere; }
  div[role='status']:not(:has(p)) { display: none; }
</style>
