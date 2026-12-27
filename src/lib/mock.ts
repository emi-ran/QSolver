// Browser-only stand-in for the Rust side. Imported behind import.meta.env.DEV.
// Bar: /answer.html?state=solving|choice|blank|multi|open|math|long|error|none
// Main: /index.html?mock=full|empty&theme=light|dark&lang=tr|en&hotkey=...#/history|providers|settings
// demo=menu|keymenu|add|addkey|test opens that piece of the providers page.
import type { Backend } from './api';
import type { Commands, Events, HistoryDetail, Provider, ProviderKey, Settings, SolveState } from './types';

let settings: Settings = { language: 'tr', theme: 'system', hotkey: 'Ctrl+Shift+Q', effort: 'balanced', answerOnly: false, providerMode: 'fixed' };

const key = (id: string, name: string, hint: string, more: Partial<ProviderKey> = {}): ProviderKey => ({
  id, name, hint, enabled: true, status: 'ready', retryAt: null, ...more,
});

let providers: Provider[] = [
  {
    id: 'p1', kind: 'gemini', name: 'Gemini', baseUrl: 'https://generativelanguage.googleapis.com/v1beta', model: 'gemini-helium', enabled: true, keyMode: 'rotate',
    keys: [
      key('k1', 'Kişisel', 'a1b2'),
      key('k2', 'Okul', 'x9Qe', { status: 'limited', retryAt: new Date(Date.now() + 12 * 60_000).toISOString() }),
      key('k3', 'Yedek', '7fKd', { enabled: false }),
      key('k4', 'Eski hesap', 'Zp0c', { status: 'invalid' }),
    ],
  },
  { id: 'p2', kind: 'openai', name: 'Ev sunucusu', baseUrl: 'http://192.168.1.20:11434/v1', model: 'qwen3-vl', enabled: true, keyMode: 'fixed', keys: [] },
  { id: 'p3', kind: 'openai', name: 'OpenRouter', baseUrl: 'https://openrouter.ai/api/v1', model: 'google/gemini-4-hydrogen', enabled: false, keyMode: 'fixed', keys: [key('k5', 'Deneme', 'm3Rt')] },
];

/** Only the last 4 characters of a key are ever kept. */
const newKey = (name: string, apiKey: string, count: number) =>
  key(crypto.randomUUID(), name.trim() || `${settings.language === 'tr' ? 'Anahtar' : 'Key'} ${count + 1}`, apiKey.length < 12 ? '' : apiKey.slice(-4));

const changed = () => emit('providers-changed', providers);

function editProvider(id: string, edit: (provider: Provider) => Partial<Provider>): Provider {
  providers = providers.map((item) => (item.id === id ? { ...item, ...edit(item) } : item));
  changed();
  return providers.find((item) => item.id === id)!;
}

const ago = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString();

const samples: Omit<HistoryDetail, 'id' | 'createdAt' | 'model' | 'hasImage' | 'providerName' | 'durationMs'>[] = [
  { kind: 'choice', title: 'Dili etkileyen olgular', subject: 'Türk Dili', answers: [{ label: null, choice: 'E', text: 'Topografya' }], explanation: 'Din, kültür, zaman ve siyaset dili **doğrudan** etkiler. Topografya, yani yer şekilleri, doğrudan etkilemez.' },
  { kind: 'open', title: 'Gökyüzünün rengi', subject: 'Fizik', answers: [{ label: null, choice: null, text: 'Havadaki moleküller, güneş ışığının mavi kısmını kırmızı kısmından daha çok saçar.' }], explanation: 'Rayleigh saçılması dalga boyunun dördüncü kuvvetiyle ters orantılıdır: $I \\propto \\lambda^{-4}$.' },
  { kind: 'blank', title: 'Cumhuriyetin ilanı', subject: 'Tarih', answers: [{ label: '1', choice: null, text: 'Ankara' }, { label: '2', choice: null, text: '1923' }], explanation: '1. Başkent 13 Ekim 1923’te Ankara oldu.\n2. Cumhuriyet 29 Ekim 1923’te ilan edildi.' },
  { kind: 'choice', title: 'İkinci dereceden denklem', subject: 'Matematik', answers: [{ label: null, choice: 'C', text: '$x = 3$' }], explanation: 'Denklem $x^2 - 6x + 9 = 0$ olarak yazılır:\n\n$$(x-3)^2 = 0$$\n\nBu yüzden tek kök $x = 3$ olur.' },
  { kind: 'choice', title: 'Aşağıdaki paragrafta altı çizili sözcüğün cümleye kattığı anlam bakımından en uygun seçenek hangisidir', subject: 'Türk Dili', answers: [{ label: null, choice: 'A', text: 'Yazarın, anlattığı olayın üzerinden uzun zaman geçtiğini sezdirmesi' }], explanation: 'Sözcük, geçmişe duyulan özlemi sezdirir.' },
];

let history: HistoryDetail[] = Array.from({ length: 120 }, (_, i) => ({
  ...samples[i % samples.length],
  id: `h${i}`,
  createdAt: ago(i * 5),
  model: 'gemini-helium',
  providerName: 'Gemini',
  hasImage: true,
  durationMs: [5800, 12400, null, 400, 31000][i % 5],
}));

const handlers = new Map<string, Set<(payload: unknown) => void>>();
const emit = <K extends keyof Events>(event: K, payload: Events[K]) => handlers.get(event)?.forEach((handler) => handler(payload));

const base: SolveState = {
  id: 's1', phase: 'done', kind: 'choice', title: '', subject: '', answers: [], explanation: '',
  providerName: 'Gemini', model: 'gemini-helium', answerOnly: false, error: null, historyId: 'h0',
};

function fromSample(index: number): SolveState {
  const { kind, title, subject, answers, explanation } = samples[index];
  return { ...base, kind, title, subject, answers, explanation };
}

const states: Record<string, SolveState> = {
  solving: { ...base, phase: 'solving', kind: null },
  choice: fromSample(0),
  blank: { ...base, kind: 'blank', answers: [{ label: null, choice: null, text: '100' }], explanation: 'Saf su, 1 atm basınçta 100 °C’de kaynar.' },
  multi: fromSample(2),
  open: fromSample(1),
  math: fromSample(3),
  long: { ...fromSample(0), explanation: Array.from({ length: 12 }, (_, i) => `### Adım ${i + 1}\n\nVerilen ifadeyi sadeleştirip $a_{${i + 1}} = ${i + 1}^2$ değerini bul, sonra sonucu bir önceki adımla karşılaştır.`).join('\n\n') },
  error: { ...base, phase: 'error', kind: null, error: { code: 'network', message: 'connection refused' } },
  none: { ...base, kind: 'none' },
};

const params = new URLSearchParams(location.search);
const theme = params.get('theme');
if (theme === 'light' || theme === 'dark') settings.theme = theme;
if (params.get('lang') === 'en') settings.language = 'en';
settings.hotkey = params.get('hotkey') ?? settings.hotkey;
let legacy = true;
const sample = providers.slice(0, 1);
if (params.get('mock') === 'empty') {
  providers = [];
  history = [];
}

/** Clicks through to a state that a screenshot cannot reach by itself. */
const demos: Record<string, string[]> = {
  menu: ['section:nth-of-type(2) .head [aria-haspopup]'],
  keymenu: ['section li:last-child [aria-haspopup]'],
  add: ['header .add, .empty button'],
  addkey: ['section .add'],
  test: ['section li [aria-haspopup]', ':popover-open [role="menuitem"]'],
};
(demos[params.get('demo') ?? ''] ?? []).forEach((selector, step) =>
  setTimeout(() => document.querySelector<HTMLElement>(`.view:not([hidden]) ${selector}`)?.click(), 600 + step * 300),
);
let solve: SolveState | null = states[params.get('state') ?? 'choice'] ?? states.choice;
let runs = 0;

/** Plays a solve: solving, then the answer with a streaming explanation, then done. */
function play(target: SolveState) {
  const id = `run${++runs}`;
  const push = (next: SolveState) => {
    solve = next;
    emit('solve-state', next);
  };
  push({ ...states.solving, id });
  let length = 0;
  setTimeout(function stream() {
    if (solve?.id !== id) return;
    length += 24;
    const done = length >= target.explanation.length;
    push({ ...target, id, phase: done ? 'done' : 'answered', explanation: target.explanation.slice(0, length) });
    if (!done) setTimeout(stream, 50);
  }, 900);
}

const wait = (duration = 400) => new Promise((resolve) => setTimeout(resolve, duration));

function screenshot(): Promise<ArrayBuffer> {
  const canvas = Object.assign(document.createElement('canvas'), { width: 640, height: 240 });
  const context = canvas.getContext('2d')!;
  context.fillStyle = '#fff';
  context.fillRect(0, 0, 640, 240);
  context.fillStyle = '#1d2126';
  context.font = '18px Segoe UI';
  ['Aşağıdakilerden hangisi dili doğrudan etkileyen', 'olgulardan biri değildir?', 'A) Din', 'B) Kültür', 'C) Zaman', 'D) Siyaset', 'E) Topografya'].forEach(
    (line, i) => context.fillText(line, 24, 36 + i * 30),
  );
  return new Promise((resolve) => canvas.toBlob((blob) => resolve(blob!.arrayBuffer())));
}

type Handlers = { [K in keyof Commands]: (args: Commands[K][0]) => Commands[K][1] | Promise<Commands[K][1]> };

const commands: Handlers = {
  get_settings: () => settings,
  save_settings: ({ settings: next }) => {
    if (next.hotkey === 'Ctrl+Alt+Delete') throw { code: 'hotkey_taken', message: '' };
    settings = next;
    emit('settings-changed', next);
    return next;
  },
  get_autostart: () => false,
  set_autostart: ({ enabled }) => enabled,
  get_hotkey_status: () => ({ hotkey: settings.hotkey, registered: true }),
  list_providers: () => providers,
  save_provider: ({ provider, apiKey }) => {
    const old = providers.find((item) => item.id === provider.id);
    const keys = old?.keys ?? [];
    const saved: Provider = {
      ...provider,
      id: provider.id ?? crypto.randomUUID(),
      keys: apiKey ? [...keys, newKey('', apiKey, keys.length)] : keys,
    };
    providers = old ? providers.map((item) => (item === old ? saved : item)) : [...providers, saved];
    changed();
    return saved;
  },
  delete_provider: ({ id }) => {
    providers = providers.filter((item) => item.id !== id);
    changed();
  },
  reorder_providers: ({ ids }) => {
    providers = ids.map((id) => providers.find((item) => item.id === id)!);
    changed();
    return providers;
  },
  add_key: ({ providerId, name, apiKey }) =>
    editProvider(providerId, ({ keys }) => ({ keys: [...keys, newKey(name, apiKey, keys.length)] })),
  update_key: ({ providerId, keyId, name, enabled }) =>
    editProvider(providerId, ({ keys }) => ({ keys: keys.map((item) => (item.id === keyId ? { ...item, name, enabled } : item)) })),
  delete_key: ({ providerId, keyId }) =>
    editProvider(providerId, ({ keys }) => ({ keys: keys.filter((item) => item.id !== keyId) })),
  reorder_keys: ({ providerId, ids }) =>
    editProvider(providerId, ({ keys }) => ({ keys: ids.map((id) => keys.find((item) => item.id === id)!) })),
  list_models: async () => {
    await wait();
    return ['gemini-helium', 'gemini-4-hydrogen', 'qwen3-vl', ...Array.from({ length: 57 }, (_, index) => `cx/model-${index + 1}`)];
  },
  test_provider: async ({ keyId }) => {
    await wait(900);
    const tested = providers.flatMap((item) => item.keys).find((item) => item.id === keyId);
    if (tested?.status === 'limited') {
      return { ok: false, vision: false, latencyMs: 210, error: { code: 'rate_limit', message: '429' } };
    }
    return { ok: true, vision: true, latencyMs: 840, error: null };
  },
  start_capture: () => play(states.choice),
  get_solve_state: () => solve,
  retry_solve: () => play(states.choice),
  cancel_solve: () => {},
  resize_answer: ({ height }) => console.debug('resize_answer', height),
  close_answer: () => console.debug('close_answer'),
  open_main: ({ view }) => void (location.href = `/index.html#/${view}`),
  list_history: ({ query, subject, limit, offset }) => {
    const needle = query.toLocaleLowerCase('tr');
    const found = history.filter(
      (item) => (!subject || item.subject === subject) && `${item.title} ${item.answers.map((a) => a.text).join(' ')}`.toLocaleLowerCase('tr').includes(needle),
    );
    return { items: found.slice(offset, offset + limit), total: found.length };
  },
  get_history: ({ id }) => {
    const item = history.find((entry) => entry.id === id);
    if (!item) throw { code: 'not_found', message: '' };
    return item;
  },
  get_history_image: screenshot,
  list_subjects: () => [...new Set(history.map((item) => item.subject))],
  delete_history: ({ id }) => {
    history = history.filter((item) => item.id !== id);
    emit('history-changed', null);
  },
  clear_history: () => {
    history = [];
    emit('history-changed', null);
  },
  get_legacy_status: () => (legacy ? { available: true, keys: 2, solutions: 37 } : { available: false, keys: 0, solutions: 0 }),
  import_legacy: async () => {
    await wait();
    legacy = false;
    if (!providers.length) providers = sample;
    changed();
    return { available: true, keys: 2, solutions: 37 };
  },
  check_update: async () => {
    await wait();
    return { current: '2.0.0', latest: '2.0.1', newer: true, url: null };
  },
  open_release_page: () => {},
  copy_text: ({ text }) => navigator.clipboard?.writeText(text),
};

export const mock: Backend = {
  async invoke(command, args) {
    return (commands[command as keyof Commands] as (args: unknown) => unknown)(args);
  },
  async listen(event, handler) {
    const set = handlers.get(event) ?? new Set();
    handlers.set(event, set.add(handler));
    return () => void set.delete(handler);
  },
};
