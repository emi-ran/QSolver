<script lang="ts">
  import { tick } from 'svelte';
  import { call, openMain, toAppError } from '../lib/api';
  import { copyValue } from '../lib/answers';
  import AnswerList from '../lib/components/AnswerList.svelte';
  import CopyButton from '../lib/components/CopyButton.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Markdown from '../lib/components/Markdown.svelte';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import { ms } from '../lib/motion';
  import type { AppError, ErrorCode, SolveState } from '../lib/types';

  /** Room around the bar for its shadow. Included in the height sent to resize_answer. */
  const PAD = 12;
  const PROVIDER_ERRORS: ErrorCode[] = ['no_provider', 'auth', 'model_not_found', 'no_vision'];

  let { solve }: { solve: SolveState } = $props();

  let row = $state<HTMLElement>();
  let scroller = $state<HTMLElement>();
  let copyButton = $state<CopyButton>();
  let expanded = $state(false);
  let opened = $state(false);
  let content = $state<HTMLElement>();
  let tall = $state(false);
  let panelHeight = $state(0);
  let closing = $state(false);
  let actionError = $state<AppError | null>(null);
  let trayHint = $state(false);

  const hasAnswer = $derived(
    (solve.phase === 'answered' || solve.phase === 'done') && solve.kind !== 'none' && solve.answers.length > 0,
  );
  const error = $derived.by((): AppError | null => {
    if (actionError) return actionError;
    if (solve.phase === 'error') return solve.error ?? { code: 'unknown', message: '' };
    if (solve.phase === 'cancelled') return { code: 'cancelled', message: '' };
    if (solve.phase === 'done' && solve.kind !== 'none' && !solve.answers.length) return { code: 'bad_response', message: '' };
    return null;
  });
  const noQuestion = $derived(!error && solve.kind === 'none' && solve.phase !== 'solving');
  const canExplain = $derived(
    hasAnswer && !error && !solve.answerOnly && (solve.phase === 'answered' || !!solve.explanation.trim() || !!solve.error),
  );
  const answerText = $derived(copyValue(solve.answers));

  $effect(() => {
    if (!canExplain) expanded = false;
  });

  // The window grows before the content does, and shrinks after it.
  let windowHeight = 0;
  let sequence = 0;
  let shrinkTimer: ReturnType<typeof setTimeout> | undefined;
  let resizing: Promise<void> = Promise.resolve();

  function resize(height: number) {
    windowHeight = height;
    resizing = call('resize_answer', { height }).catch(() => {});
  }

  async function fit() {
    const current = ++sequence;
    await tick();
    if (!row || current !== sequence) return;
    // Glyphs reach past their line box; only a really long answer may show a scrollbar.
    tall = !!content && content.scrollHeight > 240;
    const target = expanded && scroller ? scroller.offsetHeight : 0;
    const total = Math.ceil(row.offsetHeight + target + 2 + PAD * 2);
    clearTimeout(shrinkTimer);
    if (total >= windowHeight) {
      if (total > windowHeight) resize(total);
      // Also waits for a resize another call has already started.
      await resizing;
      if (current === sequence) panelHeight = target;
    } else {
      panelHeight = target;
      shrinkTimer = setTimeout(() => resize(total), ms(200));
    }
  }

  $effect(() => {
    // Also refit on state changes: a hidden webview may not deliver resize observations.
    void [expanded, solve.phase, solve.answers.length, error, trayHint];
    if (!row) return;
    const observer = new ResizeObserver(() => void fit());
    observer.observe(row);
    if (scroller) observer.observe(scroller);
    void fit();
    return () => observer.disconnect();
  });

  $effect(() => () => {
    sequence++;
    clearTimeout(shrinkTimer);
  });

  async function toggle() {
    if (!expanded) {
      opened = true;
      await tick();
    }
    expanded = !expanded;
  }

  function close() {
    if (closing) return;
    closing = true;
    setTimeout(() => void call('close_answer').catch(() => (closing = false)), ms(110));
  }

  async function retry() {
    actionError = null;
    try {
      await call('retry_solve');
    } catch (reason) {
      actionError = toAppError(reason);
    }
  }

  async function toProviders() {
    try {
      await openMain('providers');
      close();
    } catch {
      trayHint = true;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'c' && !window.getSelection()?.toString()) {
      if (hasAnswer && !error) {
        event.preventDefault();
        void copyButton?.copy();
      }
    }
  }
</script>

<svelte:window {onkeydown} />

<main class={{ closing }} style:padding="{PAD}px">
  <div class="bar">
    <div class="row" bind:this={row}>
      <div class={['content', { tall }]} role="status" bind:this={content}>
        {#if error}
          <span class="message" title={error.message || undefined}>{trayHint ? t('settingsFromTray') : errorText(error.code)}</span>
        {:else if noQuestion}
          <span class="message">{t('noQuestion')}</span>
        {:else if hasAnswer}
          <AnswerList answers={solve.answers} kind={solve.kind} />
        {:else}
          <span class="solving"><span class="spinner" aria-hidden="true"></span>{t('solving')}</span>
        {/if}
      </div>
      <div class="actions">
        {#if error && PROVIDER_ERRORS.includes(error.code)}
          <button type="button" onclick={toProviders}>{t('providers')}</button>
        {:else if error || noQuestion}
          <button type="button" onclick={retry}>{t('retry')}</button>
        {:else if hasAnswer}
          <CopyButton bind:this={copyButton} text={answerText} quiet />
          {#if canExplain}
            <button type="button" class="quiet" aria-expanded={expanded} aria-controls="explanation" onclick={toggle}>
              <span class="labels">
                <span class={{ off: expanded }} aria-hidden={expanded}>{t('solution')}</span>
                <span class={{ off: !expanded }} aria-hidden={!expanded}>{t('hide')}</span>
              </span>
            </button>
          {/if}
        {/if}
        <button type="button" class="quiet icon" aria-label={t('close')} title={t('close')} onclick={close}>
          <Icon name="close" />
        </button>
      </div>
    </div>
    <div id="explanation" class={['panel', { expanded }]} style:height="{panelHeight}px" inert={!expanded}>
      {#if opened}
        <div class="scroller" bind:this={scroller}>
          <Markdown source={solve.explanation} streaming={solve.phase !== 'done'} />
          {#if solve.error}<p class="error-text" role="alert">{errorText(solve.error.code)}</p>{/if}
        </div>
      {/if}
    </div>
  </div>
</main>

<style>
  main { animation: enter 140ms ease-out; transition: opacity 100ms ease-in, transform 100ms ease-in; }
  main.closing { opacity: 0; transform: translateY(4px); pointer-events: none; }
  @keyframes enter { from { opacity: 0; transform: translateY(6px); } }

  .bar { background: var(--surface); border: 1px solid var(--line); border-radius: 10px; box-shadow: var(--shadow); overflow: hidden; }
  .row { display: flex; align-items: flex-start; gap: 8px; min-height: 52px; padding: 10px 8px 10px 16px; }
  .content { flex: 1; min-width: 0; min-height: 32px; display: flex; flex-direction: column; justify-content: center; max-height: 240px; overflow: hidden; }
  .content.tall { overflow-y: auto; }
  /* Centred while it fits, scrollable from the top when a long answer does not. */
  .content > :global(*) { flex-shrink: 0; }
  .actions { display: flex; gap: 0; }
  .actions button:not(.quiet) { margin-right: 4px; }
  .solving { display: flex; align-items: center; gap: 8px; color: var(--muted); }
  .spinner { width: 14px; height: 14px; border: 2px solid var(--line); border-top-color: var(--muted); border-radius: 50%; animation: spin 800ms linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }

  .labels { display: grid; }
  .labels span { grid-area: 1 / 1; }
  .off { visibility: hidden; }

  .panel { overflow: hidden; visibility: hidden; transition: height 180ms ease, visibility 0s 180ms; }
  .panel.expanded { visibility: visible; transition: height 180ms ease; }
  .scroller { max-height: 320px; overflow-y: auto; overscroll-behavior: contain; padding: 12px 16px; border-top: 1px solid var(--line); }
</style>
