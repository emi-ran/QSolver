<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { call, on, toAppError } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import type ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Markdown from '../lib/components/Markdown.svelte';
  import { dayLabel, durationLabel, timeLabel } from '../lib/format';
  import { errorText, t } from '../lib/i18n/index.svelte';
  import type { AppError, HistoryItem } from '../lib/types';
  import Detail from './Detail.svelte';

  let { confirm, oncapture, active }: { confirm?: ConfirmDialog; oncapture: () => void; active: boolean } = $props();

  const PAGE = 50;
  const narrow = new MediaQuery('(max-width: 759px)');

  let items = $state.raw<HistoryItem[]>([]);
  let total = $state(0);
  let subjects = $state.raw<string[]>([]);
  let query = $state('');
  let subject = $state('');
  let selected = $state<string | null>(null);
  let focused = $state<string | null>(null);
  let loaded = $state(false);
  /** No history at all, as opposed to a search without matches. Only a finished load decides it. */
  let empty = $state(false);
  let error = $state<AppError | null>(null);
  let list = $state<HTMLElement>();

  let loading = false;
  let sequence = 0;
  let debounce: ReturnType<typeof setTimeout> | undefined;

  const filtered = $derived(query.trim() !== '' || subject !== '');
  const groups = $derived.by(() => {
    const result: { day: string; items: HistoryItem[] }[] = [];
    for (const item of items) {
      const day = dayLabel(item.createdAt);
      if (result.at(-1)?.day !== day) result.push({ day, items: [] });
      result.at(-1)!.items.push(item);
    }
    return result;
  });
  const tabStop = $derived(items.some((item) => item.id === (focused ?? selected)) ? (focused ?? selected) : items[0]?.id);

  async function load(mode: 'reset' | 'more' | 'refresh') {
    if (mode === 'more' && (loading || items.length >= total)) return;
    const current = ++sequence;
    loading = true;
    const unfiltered = !query.trim() && !subject;
    try {
      const page = await call('list_history', {
        query: query.trim(),
        subject: subject || null,
        limit: mode === 'refresh' ? Math.max(items.length, PAGE) : PAGE,
        offset: mode === 'more' ? items.length : 0,
      });
      if (current !== sequence) return;
      items = mode === 'more' ? [...items, ...page.items] : page.items;
      total = page.total;
      if (mode !== 'more') empty = unfiltered && !page.total;
      loaded = true;
      error = null;
      if (mode === 'reset') list?.scrollTo(0, 0);
      if (selected && mode !== 'more' && !items.some((item) => item.id === selected)) selected = null;
      if (!selected && !narrow.current) selected = items[0]?.id ?? null;
    } catch (reason) {
      if (current === sequence) error = toAppError(reason);
    } finally {
      if (current === sequence) loading = false;
    }
    if (current === sequence && !error) {
      await tick();
      onscroll();
    }
  }

  async function loadSubjects() {
    subjects = await call('list_subjects').catch(() => []);
    if (subject && !subjects.includes(subject)) {
      subject = '';
      await load('reset');
    }
  }

  function onscroll() {
    // A hidden list has no size; loading then would walk the whole history.
    if (list && list.clientHeight && list.scrollHeight - list.scrollTop - list.clientHeight < 200) void load('more');
  }

  function search() {
    clearTimeout(debounce);
    debounce = setTimeout(() => void load('reset'), 150);
  }

  async function onkeydown(event: KeyboardEvent) {
    const index = items.findIndex((item) => item.id === tabStop);
    const next = {
      ArrowDown: Math.min(index + 1, items.length - 1),
      ArrowUp: Math.max(index - 1, 0),
      Home: 0,
      End: items.length - 1,
    }[event.key];
    if (next === undefined || !items[next]) return;
    event.preventDefault();
    const { id } = items[next];
    focused = id;
    // In the narrow layout selecting would replace the list, so arrows only move.
    if (!narrow.current) selected = id;
    await tick();
    list?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)?.focus();
  }

  async function back() {
    const id = selected;
    selected = null;
    await tick();
    if (id) list?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)?.focus();
  }

  function removed(id: string) {
    const index = items.findIndex((item) => item.id === id);
    const neighbour = items[index + 1] ?? items[index - 1];
    if (selected === id) selected = narrow.current ? null : (neighbour?.id ?? null);
    items = items.filter((item) => item.id !== id);
    total = Math.max(0, total - 1);
    if (!total && !filtered) empty = true;
  }

  $effect(() => {
    if (!narrow.current && !selected && items.length) selected = items[0].id;
  });

  onMount(() => {
    void load('reset');
    void loadSubjects();
    const stop = on('history-changed', () => {
      void load('refresh');
      void loadSubjects();
    });
    return () => {
      clearTimeout(debounce);
      void stop.then((unlisten) => unlisten());
    };
  });

  $effect(() => {
    if (active) untrack(onscroll);
  });
</script>

<svelte:window onresize={onscroll} />

{#if loaded && empty}
  <div class="empty">
    <p>{t('emptyHistory', { hotkey: app.settings.hotkey })}</p>
    <button type="button" class="primary" onclick={oncapture}>{t('select')}</button>
  </div>
{:else if error && !items.length}
  <div class="empty">
    <p class="error-text" role="alert">{errorText(error.code)}</p>
    <button type="button" onclick={() => load('reset')}>{t('retry')}</button>
  </div>
{:else if loaded}
  <div class={['history', { narrow: narrow.current }]}>
    <section class="side" hidden={narrow.current && !!selected}>
      <div class="filters">
        <span class="search">
          <Icon name="search" />
          <input type="search" placeholder={t('search')} aria-label={t('search')} bind:value={query} oninput={search} />
        </span>
        <span class="select">
          <select aria-label={t('subject')} bind:value={subject} onchange={() => load('reset')}>
            <option value="">{t('allSubjects')}</option>
            {#each subjects as name (name)}<option value={name}>{name}</option>{/each}
          </select>
          <Icon name="chevron" />
        </span>
      </div>
      <!-- The rows are the focusable elements; the container only listens for arrows. -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="list" bind:this={list} {onscroll} {onkeydown}>
        {#each groups as group (group.day)}
          <h3 class="meta">{group.day}</h3>
          <ul>
            {#each group.items as item (item.id)}
              <li>
                <button
                  type="button"
                  class="item"
                  data-id={item.id}
                  aria-current={selected === item.id ? 'true' : undefined}
                  tabindex={tabStop === item.id ? 0 : -1}
                  onclick={() => {
                    selected = item.id;
                    focused = item.id;
                  }}
                >
                  <span class="answer">
                    {#if item.answers.length}
                      {#each item.answers as answer, index (index)}
                        {#if index}<span class="sep">·</span>{/if}
                        {#if answer.choice}<strong>{answer.choice}</strong>{/if}
                        {#if answer.text.trim()}<span class={{ aside: !!answer.choice }}><Markdown source={answer.text} inline /></span>{/if}
                      {/each}
                    {:else}
                      {t('noQuestion')}
                    {/if}
                  </span>
                  <span class="title">{item.title || t('untitled')}</span>
                  <span class="meta foot">
                    <span>{[item.subject, durationLabel(item.durationMs)].filter(Boolean).join(' · ')}</span>
                    <span>{timeLabel(item.createdAt)}</span>
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        {/each}
        {#if !items.length}<p class="meta none">{t('noMatch')}</p>{/if}
        {#if error}<p class="error-text none" role="alert">{errorText(error.code)}</p>{/if}
      </div>
    </section>
    <section class="detail" hidden={narrow.current && !selected}>
      {#if selected}
        <Detail id={selected} {confirm} onback={narrow.current ? back : undefined} onremoved={removed} />
      {:else}
        <p class="meta none">{t('pickOne')}</p>
      {/if}
    </section>
  </div>
{/if}

<style>
  .empty { display: grid; justify-items: center; gap: 12px; padding: 120px 24px; text-align: center; color: var(--muted); }
  .history { display: grid; grid-template-columns: clamp(260px, 38%, 320px) minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); height: 100%; }
  .history.narrow { grid-template-columns: minmax(0, 1fr); }
  .side { display: flex; flex-direction: column; min-height: 0; border-right: 1px solid var(--line); }
  .side[hidden] { display: none; }
  .narrow .side { border-right: 0; }
  .filters { display: grid; gap: 8px; padding: 12px; border-bottom: 1px solid var(--line); }
  .narrow .filters { grid-template-columns: minmax(0, 1fr) minmax(0, 180px); }
  .search { position: relative; display: block; }
  .search :global(svg) { position: absolute; top: 8px; left: 9px; color: var(--muted); pointer-events: none; }
  .search input[type='search'] { padding-left: 31px; }
  .list { flex: 1; overflow-y: auto; scrollbar-gutter: stable; padding: 0 0 8px 8px; }
  h3 { padding: 12px 8px 4px; }
  ul { display: grid; gap: 2px; margin: 0; padding: 0; list-style: none; }
  li { min-width: 0; }
  .item { display: grid; grid-template-columns: minmax(0, 1fr); justify-content: stretch; gap: 1px; width: 100%; padding: 8px; border: 0; border-radius: 8px; background: transparent; text-align: left; }
  .item:hover { background: var(--hover); }
  .item[aria-current='true'] { background: var(--active); }
  .item:focus-visible { outline-offset: -2px; }
  .answer, .title, .foot span:first-child { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .answer { font-size: 14px; font-weight: 600; line-height: 22px; }
  .answer strong { color: var(--accent); font-size: 16px; font-weight: 700; }
  .answer > :global(* + *) { margin-left: 6px; }
  .aside, .sep { font-weight: 400; }
  .foot { display: flex; justify-content: space-between; gap: 8px; font-variant-numeric: tabular-nums; }
  .none { padding: 16px 8px; }
  .detail { min-height: 0; overflow-y: auto; scrollbar-gutter: stable; }
  .detail > .none { padding: 24px; }
</style>
