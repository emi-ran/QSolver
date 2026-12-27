<script lang="ts" module>
  export interface MenuItem {
    label: string;
    icon: 'edit' | 'up' | 'down' | 'trash' | 'test';
    danger?: boolean;
    run: () => void;
  }
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';

  let { label, items }: { label: string; items: MenuItem[] } = $props();

  let trigger = $state<HTMLButtonElement>();
  let menu = $state<HTMLElement>();
  let open = $state(false);
  const id = $props.id();

  export function focus() {
    trigger?.focus();
  }

  const rows = () => [...menu!.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];

  // A manual popover lives in the top layer, so no scroll area or group can clip it.
  async function show(from: 'first' | 'last' = 'first') {
    open = true;
    menu!.showPopover();
    await tick();
    const anchor = trigger!.getBoundingClientRect();
    const { offsetWidth: width, offsetHeight: height } = menu!;
    const below = anchor.bottom + 4 + height <= window.innerHeight - 8;
    menu!.style.left = `${Math.max(8, Math.min(anchor.right - width, window.innerWidth - width - 8))}px`;
    menu!.style.top = `${below ? anchor.bottom + 4 : Math.max(8, anchor.top - height - 4)}px`;
    menu!.classList.toggle('above', !below);
    rows().at(from === 'first' ? 0 : -1)?.focus({ preventScroll: true });
  }

  function hide() {
    if (!open) return;
    open = false;
    menu!.hidePopover();
  }

  async function choose(item: MenuItem) {
    hide();
    trigger?.focus();
    item.run();
    await tick();
    // Moving a row drops focus.
    if (trigger?.isConnected && document.activeElement === document.body) trigger.focus();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      hide();
      trigger?.focus();
      return;
    }
    if (event.key === 'Tab') {
      // Back to the trigger first, so Tab continues from there.
      trigger?.focus();
      hide();
      return;
    }
    const list = rows();
    const at = list.indexOf(document.activeElement as HTMLButtonElement);
    const next = {
      ArrowDown: (at + 1) % list.length,
      ArrowUp: (at - 1 + list.length) % list.length,
      Home: 0,
      End: list.length - 1,
    }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    list[next]?.focus();
  }

  $effect(() => {
    if (!open) return;
    const outside = (event: Event) => {
      const target = event.target as Node;
      if (!menu?.contains(target) && !trigger?.contains(target)) hide();
    };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('scroll', outside, true);
    window.addEventListener('resize', hide);
    window.addEventListener('blur', hide);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('scroll', outside, true);
      window.removeEventListener('resize', hide);
      window.removeEventListener('blur', hide);
    };
  });
</script>

<button
  type="button"
  class={['quiet', 'icon', { open }]}
  bind:this={trigger}
  aria-label={label}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-controls={id}
  onclick={() => (open ? hide() : show())}
  onkeydown={(event) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      void show(event.key === 'ArrowDown' ? 'first' : 'last');
    }
  }}
>
  <Icon name="more" />
</button>
<div {id} class="menu" role="menu" tabindex="-1" aria-label={label} popover="manual" bind:this={menu} {onkeydown}>
  {#each items as item (item.label)}
    {#if item.danger}<hr />{/if}
    <button type="button" role="menuitem" tabindex="-1" class={{ danger: item.danger }} onclick={() => choose(item)}>
      <Icon name={item.icon} />{item.label}
    </button>
  {/each}
</div>

<style>
  .icon.open { background: var(--active); color: var(--ink); }
  .menu {
    position: fixed; inset: auto; margin: 0; min-width: 188px; padding: 4px;
    border: 1px solid var(--line-strong); border-radius: 8px;
    background: var(--surface); color: var(--ink); box-shadow: var(--pop);
    opacity: 0; translate: 0 -4px;
    transition: opacity 90ms ease-in, translate 90ms ease-in, display 90ms allow-discrete, overlay 90ms allow-discrete;
  }
  .menu:global(.above) { translate: 0 4px; }
  .menu:popover-open { opacity: 1; translate: 0; transition-duration: 130ms; transition-timing-function: ease-out; }
  @starting-style {
    .menu:popover-open { opacity: 0; translate: 0 -4px; }
  }
  [role='menuitem'] { display: flex; justify-content: flex-start; width: 100%; gap: 10px; padding: 0 10px; border: 0; background: transparent; }
  [role='menuitem']:hover, [role='menuitem']:focus-visible { background: var(--hover); }
  [role='menuitem']:focus-visible { outline-offset: -2px; }
  [role='menuitem'] :global(svg) { color: var(--muted); }
  .danger :global(svg) { color: inherit; }
  hr { margin: 4px 6px; border: 0; border-top: 1px solid var(--line); }
</style>
