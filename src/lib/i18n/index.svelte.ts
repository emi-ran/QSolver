import type { ErrorCode, Language } from '../types';
import { en } from './en';
import { tr } from './tr';

let language = $state<Language>('tr');

export function setLanguage(next: Language) {
  language = next;
  document.documentElement.lang = next;
}

export const locale = () => (language === 'tr' ? 'tr-TR' : 'en-GB');

type Key = Exclude<keyof typeof tr, 'errors'>;

export function t(key: Key, params: Record<string, string | number> = {}): string {
  const text = (language === 'tr' ? tr : en)[key];
  return text.replace(/\{(\w+)\}/g, (match, name: string) => String(params[name] ?? match));
}

export function errorText(code: ErrorCode): string {
  const { errors } = language === 'tr' ? tr : en;
  return errors[code] ?? errors.unknown;
}
