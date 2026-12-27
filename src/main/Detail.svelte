<script lang="ts">
  import { call, toAppError } from '../lib/api';
  import { copyValue } from '../lib/answers';
  import AnswerList from '../lib/components/AnswerList.svelte';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import CopyButton from '../lib/components/CopyButton.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Markdown from '../lib/components/Markdown.svelte';
  import Modal from '../lib/components/Modal.svelte';
  import { dayLabel, durationLabel, timeLabel } from '../lib/format';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import type { AppError, HistoryDetail } from '../lib/types';

  let { id, confirm, onback, onremoved }: {
    id: string;
    confirm?: ConfirmDialog;
    onback?: () => void;
    onremoved: (id: string) => void;
  } = $props();

  let view = $state.raw<{ detail: HistoryDetail; image: string | null } | null>(null);
  let error = $state<AppError | null>(null);
  let viewer = $state<Modal>();
  let article = $state<HTMLElement>();

  // The previous solution stays on screen until the next one is complete.
  $effect(() => {
    const wanted = id;
    let stale = false;
    void (async () => {
      try {
        const detail = await call('get_history', { id: wanted });
        let image: string | null = null;
        if (detail.hasImage) {
          const bytes = await call('get_history_image', { id: wanted }).catch(() => null);
          if (bytes) {
            image = URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
            await Object.assign(new Image(), { src: image }).decode().catch(() => {});
          }
        }
        if (stale) {
          if (image) URL.revokeObjectURL(image);
          return;
        }
        view = { detail, image };
        error = null;
        article?.parentElement?.scrollTo(0, 0);
      } catch (reason) {
        if (!stale) {
          view = null;
          error = toAppError(reason);
        }
      }
    })();
    return () => (stale = true);
  });

  $effect(() => {
    const url = view?.image;
    return () => {
      if (url) URL.revokeObjectURL(url);
    };
  });

  async function remove() {
    if (!view || !confirm) return;
    const { id: target, title } = view.detail;
    const yes = await confirm.ask({
      title: t('deleteSolution'),
      text: t('deleteSolutionText', { name: title || t('untitled') }),
      confirm: t('delete'),
    });
    if (!yes) return;
    try {
      await call('delete_history', { id: target });
      onremoved(target);
    } catch (reason) {
      error = toAppError(reason);
    }
  }
</script>

<article bind:this={article}>
  {#if onback}
    <button type="button" class="quiet back" onclick={onback}><Icon name="back" />{t('back')}</button>
  {/if}
  {#if error}<p class="error-text" role="alert">{errorText(error.code)}</p>{/if}
  {#if view}
    {const detail = $derived(view.detail)}
    <header>
      <h2>{detail.title || t('untitled')}</h2>
      <p class="meta">{[detail.subject, `${dayLabel(detail.createdAt)} ${timeLabel(detail.createdAt)}`, durationLabel(detail.durationMs)].filter(Boolean).join(' · ')}</p>
    </header>
    <div class="answers group">
      <div class="value">
        {#if detail.answers.length}<AnswerList answers={detail.answers} kind={detail.kind} />{:else}{t('noQuestion')}{/if}
      </div>
      {#if detail.answers.length}<CopyButton text={copyValue(detail.answers)} />{/if}
    </div>
    {#if view.image}
      <button type="button" class="shot" aria-label={t('enlarge')} title={t('enlarge')} onclick={() => viewer?.open()}>
        <img src={view.image} alt={t('screenshot')} />
      </button>
    {/if}
    {#if detail.explanation.trim()}<Markdown source={detail.explanation} />{/if}
    <footer>
      <span class="meta">{t('model')}: {[detail.providerName, detail.model].filter(Boolean).join(' · ')}</span>
      <button type="button" class="quiet danger" onclick={remove}><Icon name="trash" />{t('delete')}</button>
    </footer>
  {/if}
</article>

<Modal bind:this={viewer} label={t('screenshot')} wide>
  <div class="large">
    <button type="button" class="icon" aria-label={t('close')} title={t('close')} onclick={() => viewer?.close()}><Icon name="close" /></button>
    {#if view?.image}<img src={view.image} alt={t('screenshot')} />{/if}
  </div>
</Modal>

<style>
  article { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; max-width: 720px; padding: 16px 16px 16px 24px; }
  .back { justify-self: start; margin: 0 0 -4px -8px; padding-right: 12px; gap: 4px; }
  header { display: grid; gap: 2px; }
  h2 { font-size: 18px; overflow-wrap: anywhere; }
  .answers { display: flex; align-items: flex-start; gap: 16px; padding: 12px 12px 12px 16px; }
  .value { flex: 1; min-width: 0; min-height: 32px; display: grid; align-content: center; user-select: text; }
  .shot { justify-self: start; max-width: 100%; height: auto; padding: 4px; border-color: var(--line); border-radius: 10px; }
  .shot img { display: block; max-width: 100%; max-height: 180px; border-radius: 6px; }
  footer { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; padding-top: 12px; border-top: 1px solid var(--line); }
  footer button { margin-left: auto; }
  .large { display: grid; justify-items: end; gap: 8px; }
  .large img { display: block; max-width: 100%; max-height: calc(100vh - 120px); }
</style>
