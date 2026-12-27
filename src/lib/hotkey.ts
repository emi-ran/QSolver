// The contract does not fix a format; this follows the Tauri shortcut syntax, e.g. "Ctrl+Shift+Q".
export function modifiers(event: KeyboardEvent) {
  return [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', event.metaKey && 'Super'].filter(
    (name): name is string => !!name,
  );
}

/** The finished shortcut, or null while only modifiers (or an unusable key) are held. */
export function shortcut(event: KeyboardEvent): string | null {
  const { code } = event;
  if (!code || /^(Control|Alt|Shift|Meta|OS)/.test(code)) return null;
  const key = code.replace(/^Key(?=[A-Z]$)/, '').replace(/^Digit(?=\d$)/, '');
  const held = modifiers(event);
  const standalone = /^(F\d{1,2}|PrintScreen|Pause)$/.test(key);
  // A letter with Shift alone would swallow ordinary typing everywhere.
  if (!standalone && !held.some((name) => name !== 'Shift')) return null;
  return [...held, key].join('+');
}
