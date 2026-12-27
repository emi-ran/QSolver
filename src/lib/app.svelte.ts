// Settings shared by both windows. Loaded before the first paint.
import { call, initBackend, on } from './api';
import { setLanguage } from './i18n/index.svelte';
import { preloadMathFonts } from './markdown';
import type { Settings } from './types';

export const app = $state<{ settings: Settings }>({
  settings: { language: 'tr', theme: 'system', hotkey: 'Ctrl+Shift+Q', effort: 'balanced', answerOnly: false, providerMode: 'fixed' },
});

export function applySettings(settings: Settings) {
  app.settings = settings;
  setLanguage(settings.language);
  if (settings.theme === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = settings.theme;
}

export async function boot() {
  await initBackend();
  const [settings] = await Promise.all([call('get_settings').catch(() => app.settings), preloadMathFonts()]);
  applySettings(settings);
  await on('settings-changed', applySettings);
}
