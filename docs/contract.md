# QSolver 2: contract between Rust and the UI

Rust + Tauri v2 backend in `src-tauri/`, Svelte 5 + TypeScript + Vite UI in `src/`. Windows only.
All payload fields are camelCase. Commands reject with `AppError { code, message }`; the UI translates `code`
and may show `message` as detail. Stored API keys never reach the UI, only their last 4 characters.

## Windows

| Label | File | Behaviour |
|---|---|---|
| `main` | `index.html` | History and settings. Opened from the tray, destroyed on close; the app stays in the tray. Native title bar. 980x680, min 720x500 |
| `answer` | `answer.html` | The thin answer bar. Frameless, transparent, always on top, not in the taskbar, not resizable. Created hidden at startup |
| overlay | native Rust | Region selection. Not a webview |

`main` opens on a view through the URL hash `#/history`, `#/providers` or `#/settings`; if it is already open Rust emits `navigate` with `"history"`, `"providers"` or `"settings"`.

## Types

```ts
type Language = 'tr' | 'en';
type Theme = 'system' | 'light' | 'dark';
type Effort = 'fast' | 'balanced' | 'deep';
type UseMode = 'fixed' | 'rotate';                  // see "Providers and keys"
type ProviderKind = 'gemini' | 'openai';          // openai = any OpenAI-compatible endpoint
type ErrorCode = 'no_provider' | 'auth' | 'rate_limit' | 'overloaded' | 'network' | 'timeout' | 'bad_request'
  | 'model_not_found' | 'no_vision' | 'bad_response' | 'cancelled' | 'capture_failed' | 'hotkey_taken'
  | 'hotkey_invalid' | 'storage' | 'not_found' | 'unknown';
interface AppError { code: ErrorCode; message: string }

interface Settings { language: Language; theme: Theme; hotkey: string; effort: Effort; answerOnly: boolean;
  providerMode: UseMode }
interface HotkeyStatus { hotkey: string; registered: boolean }

interface Provider { id: string; kind: ProviderKind; name: string; baseUrl: string; model: string;
  enabled: boolean; keyMode: UseMode; keys: ProviderKey[] }   // both lists are in the user's order
interface ProviderKey { id: string; name: string; hint: string;   // hint = last 4 characters, "" if the key is under 12
  enabled: boolean; status: 'ready' | 'limited' | 'invalid'; retryAt: string | null }
interface ProviderInput { id: string | null; kind: ProviderKind; name: string; baseUrl: string; model: string;
  enabled: boolean; keyMode: UseMode }
interface ProviderTest { ok: boolean; vision: boolean; latencyMs: number; error: AppError | null }

type QuestionKind = 'choice' | 'blank' | 'true_false' | 'matching' | 'open' | 'none';   // none = no question found
interface Answer { label: string | null;          // question or blank number, only when there are several
  choice: string | null;                          // option letter, only for choice questions
  text: string }
interface SolveState { id: string; phase: 'solving' | 'answered' | 'done' | 'error' | 'cancelled';
  kind: QuestionKind | null; title: string; subject: string; answers: Answer[]; explanation: string;
  providerName: string; model: string; answerOnly: boolean; error: AppError | null; historyId: string | null }

interface HistoryItem { id: string; createdAt: string; kind: QuestionKind; title: string; subject: string;
  answers: Answer[]; model: string; hasImage: boolean;
  durationMs: number | null /* until the answer was shown; null for older and imported items */ }
interface HistoryDetail extends HistoryItem { explanation: string; providerName: string }
interface HistoryPage { items: HistoryItem[]; total: number }
interface LegacyStatus { available: boolean; keys: number; solutions: number }
interface UpdateInfo { current: string; latest: string | null; newer: boolean; url: string | null }
```

The answer window is 12 CSS px larger than the visible bar on every side, for the shadow. Heights sent to
`resize_answer` include that margin; Rust sets the width and offsets the position so the visible bar, not the window,
lines up with the selection. The new `solve-state` is emitted before the window is shown.

## Providers and keys

`fixed`: always start with the first enabled item in the list; use the next one only when it fails.
`rotate`: every new question starts with the item after the one that answered last; the others stay as fallback.
`providerMode` applies this to providers, `keyMode` to the keys of one provider. Disabled items are never used.

- `auth` and `rate_limit` move to the next key of the same provider, then to the next provider. Other fallback errors
  go straight to the next provider, because another key would not help.
- A key that returns `rate_limit` is `limited` until `retryAt` (the server's retry time, otherwise 60 s); `auth` makes it
  `invalid` until it is tested successfully. Such keys are tried only when nothing else is left. Status is kept in memory only.
- A Gemini provider without an enabled key is skipped. An `openai` provider with no keys at all is called without a key;
  one whose keys are all disabled is skipped.
- `list_models` and `test_provider` use `apiKey` if given, otherwise `keyId`, otherwise the first enabled key.
- `import_legacy` puts all old keys into one Gemini provider, not one provider per key.
- `get_legacy_status` counts only what has not been imported yet; `available` is false once nothing is left.
- Until `settings.json` exists, the language is the one chosen in QSolver 1 (registry), otherwise Turkish.

## Formats

`hotkey` is `[Ctrl+][Alt+][Shift+][Super+]Key`, where Key is a letter, a digit or a `KeyboardEvent.code` name, for
example `Ctrl+Shift+Q`, `Alt+1`, `F9`, `Ctrl+ArrowUp`. `createdAt` is ISO 8601. The Gemini `baseUrl` includes `/v1beta`.

`phase` is `answered` once `answers` is complete while `explanation` still streams. `answers` and `explanation`
are Markdown with LaTeX in `$...$` and `$$...$$`.

## Commands

| Command | Arguments | Returns |
|---|---|---|
| `get_settings` | | `Settings` |
| `save_settings` | `settings` | `Settings`; rejects `hotkey_taken` / `hotkey_invalid` and keeps the old hotkey |
| `get_hotkey_status` | | `HotkeyStatus` |
| `get_autostart` | | `boolean`; read from the system, not from `Settings` |
| `set_autostart` | `enabled: boolean` | `boolean`, the state afterwards |
| `list_providers` | | `Provider[]` |
| `save_provider` | `provider: ProviderInput, apiKey: string \| null` | `Provider`; a non-empty `apiKey` is added as a new key, existing keys stay |
| `delete_provider` | `id` | |
| `reorder_providers` | `ids: string[]` | `Provider[]` |
| `add_key` | `providerId, name, apiKey` | `Provider`; an empty name becomes "Anahtar 1", "Anahtar 2" ("Key 1" in English) |
| `update_key` | `providerId, keyId, name, enabled` | `Provider` |
| `delete_key` | `providerId, keyId` | `Provider`; also removes it from Credential Manager |
| `reorder_keys` | `providerId, ids: string[]` | `Provider` |
| `list_models` | `provider: ProviderInput, apiKey: string \| null, keyId: string \| null` | `string[]`; works before saving |
| `test_provider` | `provider: ProviderInput, apiKey: string \| null, keyId: string \| null` | `ProviderTest`; sends one small image request |
| `start_capture` | | |
| `get_solve_state` | | `SolveState \| null` |
| `retry_solve` | | same image again |
| `cancel_solve` | | |
| `resize_answer` | `height: number` (CSS px) | the bar keeps its width; Rust positions and clamps it |
| `open_main` | `view: 'history' \| 'providers' \| 'settings'` | opens or focuses the main window on that view |
| `close_answer` | | hides the bar and cancels a running request |
| `list_history` | `query: string, subject: string \| null, limit: number, offset: number` | `HistoryPage`, newest first |
| `get_history` | `id` | `HistoryDetail` |
| `get_history_image` | `id` | PNG bytes (`ArrayBuffer`) |
| `list_subjects` | | `string[]` |
| `delete_history` | `id` | |
| `clear_history` | | |
| `get_legacy_status` | | `LegacyStatus` |
| `import_legacy` | | `LegacyStatus` counts imported now; never changes the old files |
| `check_update` | | `UpdateInfo` |
| `open_release_page` | | |
| `copy_text` | `text` | |

## Events

| Event | Payload | When |
|---|---|---|
| `providers-changed` | `Provider[]` | After any provider or key change, status changes included, also when `retryAt` passes |
| `solve-state` | `SolveState` | Full snapshot, at most every 50 ms while streaming, always for the last one |
| `settings-changed` | `Settings` | After a save |
| `history-changed` | | After an add, delete, clear or import |
| `navigate` | `'history' \| 'providers' \| 'settings'` | The tray asks an open main window to switch |
