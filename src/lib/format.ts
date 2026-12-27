import { locale, t } from './i18n/index.svelte';

export function dayLabel(iso: string) {
  const date = new Date(iso);
  const today = new Date();
  if (date.toDateString() === today.toDateString()) return t('today');
  today.setDate(today.getDate() - 1);
  if (date.toDateString() === today.toDateString()) return t('yesterday');
  return new Intl.DateTimeFormat(locale(), { day: 'numeric', month: 'long', year: 'numeric' }).format(date);
}

export const timeLabel = (iso: string) =>
  new Intl.DateTimeFormat(locale(), { hour: '2-digit', minute: '2-digit' }).format(new Date(iso));

/** Time of day with the Turkish locative ending, which follows the last spoken number: 14:32'de, 15:00'te. */
export function atTime(iso: string) {
  const date = new Date(iso);
  const time = timeLabel(iso);
  if (locale() !== 'tr-TR') return time;
  const spoken = date.getMinutes() || date.getHours();
  const units = ['', 'de', 'de', 'te', 'te', 'te', 'da', 'de', 'de', 'da'];
  const tens = ['da', 'da', 'de', 'da', 'ta', 'de'];
  return `${time}’${spoken % 10 ? units[spoken % 10] : tens[spoken / 10]}`;
}

/** Solve time in whole seconds, at least 1; empty when unknown. */
export const durationLabel = (ms: number | null) =>
  ms === null ? '' : t('seconds', { count: Math.max(1, Math.round(ms / 1000)) });
