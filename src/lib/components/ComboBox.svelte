<script lang="ts">
  import { tick } from 'svelte';
  import { t } from '../i18n/index.svelte';
  import Icon from './Icon.svelte';

  /** A text field with suggestions: any text is allowed, the list only helps. */
  let { id, value = $bindable(), options, onpick }: {
    id: string;
    value: string;
    options: string[];
    onpick?: () => void;
  } = $props();

  let field = $state<HTMLInputElement>();
  let list = $state<HTMLElement>();
  let open = $state(false);
  /** Opening shows everything; only typing narrows the list. */
  let typed = $state(false);
  let active = $state(-1);

  const words = $derived(typed ? value.toLowerCase().split(/\s+/).filter(Boolean) : []);
  const matches = $derived(options.filter((option) => words.every((word) => option.toLowerCase().includes(word))));

  // A manual popover lives in the top layer, so no scroll area or group can clip it.
  export async function show() {
    if (!options.length) return;
    field!.focus({ preventScroll: true });
    if (open) return;
    typed = false;
    open = true;
    list!.showPopover();
    await tick();
    active = matches.indexOf(value);
    place();
    reveal('center');
  }

  function place() {
    if (!open) return;
    const { left, top, bottom, width } = field!.getBoundingClientRect();
    const under = window.innerHeight - bottom - 12;
    const above = under < 200 && top - 12 > under;
    list!.style.left = `${left}px`;
    list!.style.width = `${width}px`;
    list!.style.maxHeight = `${Math.min(288, above ? top - 12 : under)}px`;
    list!.style.top = above ? 'auto' : `${bottom + 4}px`;
    list!.style.bottom = above ? `${window.innerHeight - top + 4}px` : 'auto';
  }

  function hide() {
    if (!open) return;
    open = false;
    list!.hidePopover();
  }

  function reveal(block: ScrollLogicalPosition = 'nearest') {
    list?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block });
  }

  function pick(option: string) {
    value = option;
    hide();
    onpick?.();
  }

  async function oninput() {
    if (!open) await show();
    typed = true;
    active = value.trim() && matches.length ? 0 : -1;
    await tick();
    list?.scrollTo(0, 0);
  }

  async function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && open) {
      event.preventDefault();
      event.stopPropagation();
      hide();
    } else if (event.key === 'Enter' && open && matches[active]) {
      event.preventDefault();
      pick(matches[active]);
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      if (!options.length) return;
      event.preventDefault();
      if (!open) return void show();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      active = active < 0 ? (step > 0 ? 0 : matches.length - 1) : (active + step + matches.length) % matches.length;
      await tick();
      reveal();
    }
  }

  $effect(() => {
    if (!open) return;
    const scrolled = (event: Event) => {
      if (!list?.contains(event.target as Node)) hide();
    };
    window.addEventListener('scroll', scrolled, true);
    window.addEventListener('resize', hide);
    return () => {
      window.removeEventListener('scroll', scrolled, true);
      window.removeEventListener('resize', hide);
    };
  });
</script>

<div class="combo">
  <input
    {id}
    type="text"
    role="combobox"
    aria-expanded={open}
    aria-controls="{id}-list"
    aria-autocomplete="list"
    aria-activedescendant={open && active >= 0 ? `${id}-${active}` : undefined}
    autocomplete="off"
    spellcheck="false"
    required
    bind:value
    bind:this={field}
    {oninput}
    {onkeydown}
    onclick={() => void show()}
    onblur={hide}
  />
  {#if options.length}
    <!-- Keeping the focus in the field keeps the list open until a click is complete. -->
    <button
      type="button"
      class={['quiet', 'icon', { open }]}
      tabindex="-1"
      aria-hidden="true"
      onpointerdown={(event) => event.preventDefault()}
      onmousedown={(event) => event.preventDefault()}
      onclick={() => (open ? hide() : void show())}
    ><Icon name="chevron" /></button>
  {/if}
</div>
<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  id="{id}-list"
  class="list"
  role="listbox"
  aria-label={t('modelName')}
  popover="manual"
  bind:this={list}
  onmousedown={(event) => event.preventDefault()}
>
  {#if open}
    {#each matches as option, index (option)}
      <!-- The keyboard is handled by the field, which keeps the focus. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
      <div id="{id}-{index}" class={['option', { current: option === value }]} role="option" aria-selected={index === active} onclick={() => pick(option)}>{option}</div>
    {:else}
      <p class="meta">{t('noModel')}</p>
    {/each}
  {/if}
</div>

<style>
  .combo { position: relative; flex: 1; min-width: 0; }
  input { padding-right: 34px; font-size: 13.5px; color: var(--ink); }
  .icon { position: absolute; top: 2px; right: 2px; width: 28px; min-height: 28px; }
  .icon :global(svg) { transition: rotate 130ms; }
  .icon.open :global(svg) { rotate: 180deg; }
  .list {
    position: fixed; inset: auto; margin: 0; padding: 4px; overflow-y: auto; overscroll-behavior: contain;
    border: 1px solid var(--line-strong); border-radius: 8px;
    background: var(--surface); color: var(--ink); box-shadow: var(--pop); font-size: 13.5px;
  }
  .list:popover-open { animation: in 110ms ease-out; }
  @keyframes in { from { opacity: 0; translate: 0 -4px; } }
  .option { padding: 6px 10px; border-radius: 6px; overflow-wrap: anywhere; cursor: pointer; }
  .option:hover { background: var(--hover); }
  .option[aria-selected='true'] { background: var(--active); }
  .current { color: var(--accent); font-weight: 600; }
  p { padding: 6px 10px; }
  @media (forced-colors: active) {
    .option[aria-selected='true'] { outline: 2px solid Highlight; outline-offset: -2px; }
  }
</style>
