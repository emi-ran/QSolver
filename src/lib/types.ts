// Mirrors docs/contract.md.
export type Language = 'tr' | 'en';
export type Theme = 'system' | 'light' | 'dark';
export type Effort = 'fast' | 'balanced' | 'deep';
export type UseMode = 'fixed' | 'rotate';
export type ProviderKind = 'gemini' | 'openai';
export type ErrorCode =
  | 'no_provider' | 'auth' | 'rate_limit' | 'overloaded' | 'network' | 'timeout' | 'bad_request'
  | 'model_not_found' | 'no_vision' | 'bad_response' | 'cancelled' | 'capture_failed' | 'hotkey_taken'
  | 'hotkey_invalid' | 'storage' | 'not_found' | 'unknown';
export type View = 'history' | 'providers' | 'settings';
export interface AppError { code: ErrorCode; message: string }

export interface Settings { language: Language; theme: Theme; hotkey: string; effort: Effort; answerOnly: boolean;
  providerMode: UseMode }
export interface HotkeyStatus { hotkey: string; registered: boolean }

export interface Provider {
  id: string; kind: ProviderKind; name: string; baseUrl: string; model: string; enabled: boolean;
  keyMode: UseMode; keys: ProviderKey[];
}
export interface ProviderKey {
  id: string; name: string; hint: string; enabled: boolean;
  status: 'ready' | 'limited' | 'invalid'; retryAt: string | null;
}
export interface ProviderInput {
  id: string | null; kind: ProviderKind; name: string; baseUrl: string; model: string; enabled: boolean;
  keyMode: UseMode;
}
export interface ProviderTest { ok: boolean; vision: boolean; latencyMs: number; error: AppError | null }

export type QuestionKind = 'choice' | 'blank' | 'true_false' | 'matching' | 'open' | 'none';
export interface Answer { label: string | null; choice: string | null; text: string }
export interface SolveState {
  id: string; phase: 'solving' | 'answered' | 'done' | 'error' | 'cancelled';
  kind: QuestionKind | null; title: string; subject: string; answers: Answer[]; explanation: string;
  providerName: string; model: string; answerOnly: boolean; error: AppError | null; historyId: string | null;
}

export interface HistoryItem {
  id: string; createdAt: string; kind: QuestionKind; title: string; subject: string;
  answers: Answer[]; model: string; hasImage: boolean; durationMs: number | null;
}
export interface HistoryDetail extends HistoryItem { explanation: string; providerName: string }
export interface HistoryPage { items: HistoryItem[]; total: number }
export interface LegacyStatus { available: boolean; keys: number; solutions: number }
export interface UpdateInfo { current: string; latest: string | null; newer: boolean; url: string | null }

export interface Commands {
  get_settings: [undefined, Settings];
  save_settings: [{ settings: Settings }, Settings];
  get_hotkey_status: [undefined, HotkeyStatus];
  get_autostart: [undefined, boolean];
  set_autostart: [{ enabled: boolean }, boolean];
  list_providers: [undefined, Provider[]];
  save_provider: [{ provider: ProviderInput; apiKey: string | null }, Provider];
  delete_provider: [{ id: string }, void];
  reorder_providers: [{ ids: string[] }, Provider[]];
  add_key: [{ providerId: string; name: string; apiKey: string }, Provider];
  update_key: [{ providerId: string; keyId: string; name: string; enabled: boolean }, Provider];
  delete_key: [{ providerId: string; keyId: string }, Provider];
  reorder_keys: [{ providerId: string; ids: string[] }, Provider];
  list_models: [{ provider: ProviderInput; apiKey: string | null; keyId: string | null }, string[]];
  test_provider: [{ provider: ProviderInput; apiKey: string | null; keyId: string | null }, ProviderTest];
  start_capture: [undefined, void];
  get_solve_state: [undefined, SolveState | null];
  retry_solve: [undefined, void];
  cancel_solve: [undefined, void];
  resize_answer: [{ height: number }, void];
  close_answer: [undefined, void];
  open_main: [{ view: View }, void];
  list_history: [{ query: string; subject: string | null; limit: number; offset: number }, HistoryPage];
  get_history: [{ id: string }, HistoryDetail];
  get_history_image: [{ id: string }, ArrayBuffer];
  list_subjects: [undefined, string[]];
  delete_history: [{ id: string }, void];
  clear_history: [undefined, void];
  get_legacy_status: [undefined, LegacyStatus];
  import_legacy: [undefined, LegacyStatus];
  check_update: [undefined, UpdateInfo];
  open_release_page: [undefined, void];
  copy_text: [{ text: string }, void];
}

export interface Events {
  'providers-changed': Provider[];
  'solve-state': SolveState;
  'settings-changed': Settings;
  'history-changed': unknown;
  navigate: View;
}
