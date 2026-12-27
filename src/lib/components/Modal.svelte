<script lang="ts">
  import type { Snippet } from 'svelte';
  import { ms } from '../motion';

  let { children, label, wide = false, onclosed }: { children: Snippet; label: string; wide?: boolean; onclosed?: () => void } = $props();

  let dialog: HTMLDialogElement;
  let closing = $state(false);
  let pressedBackdrop = false;

  export function open() {
    closing = false;
    dialog.showModal();
  }

  export function close() {
    if (closing || !dialog.open) return;
    closing = true;
    // The closing class stays until the next open(), so nothing repaints after the fade.
    setTimeout(() => {
      dialog.close();
      onclosed?.();
    }, ms(120));
  }
</script>

<!-- Keyboard users close with Esc, handled by oncancel. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  aria-label={label}
  class={{ closing, wide }}
  oncancel={(event) => {
    event.preventDefault();
    close();
  }}
  onclose={() => !closing && onclosed?.()}
  onpointerdown={(event) => (pressedBackdrop = event.target === dialog)}
  onclick={(event) => pressedBackdrop && event.target === dialog && close()}
>
  <div class="body">{@render children()}</div>
</dialog>

<style>
  dialog {
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--pop);
    width: min(400px, calc(100vw - 32px));
  }
  dialog.wide { width: fit-content; max-width: calc(100vw - 32px); max-height: calc(100vh - 32px); }
  dialog::backdrop { background: rgb(0 0 0 / 0.45); }
  .body { padding: 20px; }
  dialog[open], dialog[open]::backdrop { animation: in 140ms ease-out; }
  dialog.closing, dialog.closing::backdrop { opacity: 0; transition: opacity 120ms ease-in; animation: none; }
  @keyframes in { from { opacity: 0; } }
</style>
