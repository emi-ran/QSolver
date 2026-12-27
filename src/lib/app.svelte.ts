// Settings shared by both windows. Loaded before the first paint.
import { call, initBackend, on, toAppError } from './api';
import { setLanguage } from './i18n/index.svelte';
import { preloadMathFonts } from './markdown';
import type { AppError, Settings } from './types';

export const app = $state<{ settings: Settings }>({
  settings: { language: 'tr', theme: 'system', hotkey: 'Ctrl+Shift+Q', effort: 'balanced', answerOnly: false, providerMode: 'fixed' },
});

export function applySettings(settings: Settings) {
  app.settings = settings;
  setLanguage(settings.language);
  if (settings.theme === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = settings.theme;
}

let queue: Promise<unknown> = Promise.resolve();

/**
 * Changes apply at once (except the hotkey, which Rust may reject); saves run one after another and a
 * rejected one is undone. Resolves with the error, if any.
 */
export function saveSettings(patch: Partial<Settings>): Promise<AppError | null> {
  if (patch.hotkey === undefined) applySettings({ ...app.settings, ...patch });
  const result = queue.then(async () => {
    try {
      applySettings(await call('save_settings', { settings: { ...app.settings, ...patch } }));
      return null;
    } catch (reason) {
      applySettings(await call('get_settings').catch(() => app.settings));
      return toAppError(reason);
    }
  });
  queue = result;
  return result;
}

export async function boot() {
  await initBackend();
  const [settings] = await Promise.all([call('get_settings').catch(() => app.settings), preloadMathFonts()]);
  applySettings(settings);
  await on('settings-changed', applySettings);
}
