import { tick } from 'svelte';

/** The items in a temporary order, used while a reorder is being dragged or saved. */
export function inOrder<T extends { id: string }>(items: T[], order: string[] | null): T[] {
  if (!order) return items;
  const rank = (item: T) => {
    const index = order.indexOf(item.id);
    return index < 0 ? order.length : index;
  };
  return [...items].sort((a, b) => rank(a) - rank(b));
}

export function moved(ids: string[], id: string, index: number): string[] | null {
  const from = ids.indexOf(id);
  if (from < 0 || index < 0 || index >= ids.length || index === from) return null;
  const next = [...ids];
  next.splice(index, 0, ...next.splice(from, 1));
  return next;
}

/**
 * Follows the pointer until release. Pointer events instead of HTML drag and drop, which the webview
 * intercepts on Windows. `list` must be positioned and its children must be the rows.
 */
export function trackDrag(event: PointerEvent, list: HTMLElement, from: number, onmove: (index: number) => void, onend: () => void) {
  event.preventDefault();
  let current = from;
  const move = (moveEvent: PointerEvent) => {
    const y = moveEvent.clientY - list.getBoundingClientRect().top;
    // Count the other rows whose middle is above the pointer. offsetTop ignores the running animation.
    const index = ([...list.children] as HTMLElement[]).filter(
      (row, i) => i !== current && row.offsetTop + row.offsetHeight / 2 < y,
    ).length;
    if (index !== current) {
      current = index;
      onmove(index);
    }
  };
  const stop = () => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', end);
    window.removeEventListener('pointercancel', end);
  };
  const end = () => {
    stop();
    onend();
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', end);
  window.addEventListener('pointercancel', end);
  return stop;
}

/** Moving a row drops focus; at either end the same button is disabled, so take its neighbour. */
export async function refocus(button: HTMLButtonElement, offset: number) {
  await tick();
  const other = (offset < 0 ? button.nextElementSibling : button.previousElementSibling) as HTMLElement;
  (button.disabled ? other : button).focus();
}
