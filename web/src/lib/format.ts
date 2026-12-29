// SPDX-License-Identifier: AGPL-3.0-only
import { locale, nameLocale, t, timeZone } from './i18n';

const times = (options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(locale, { timeZone, ...options });
const dateTime = times({ dateStyle: 'medium', timeStyle: 'short' });
const date = times({ dateStyle: 'medium' });
const exact = times({ dateStyle: 'medium', timeStyle: 'medium' });
const clock = times({ timeStyle: 'medium' });
const hour = times({ hour: '2-digit', minute: '2-digit' });
const count = new Intl.NumberFormat(locale);

/** All times are in the zone of this person. The server only knows UTC. */
export const formatTime = (time: number) => dateTime.format(time);
export const formatDate = (time: number) => date.format(time);
export const formatExact = (time: number) => exact.format(time);
/** `14:05:09` */
export const formatClock = (time: number) => clock.format(time);
/** `14:05` */
export const formatHour = (time: number) => hour.format(time);
export const formatNumber = (value: number) => count.format(value);

/** When the server starts to count the questions of a new day. */
export const nextDay = (now = Date.now()) => new Date(now).setUTCHours(24, 0, 0, 0);

const spanStart = times({ day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });

/** `27 Dec, 14:00–14:15`, or one time when it is only a second. */
export function formatSpan(time: number, length: number): string {
  if (length < 60_000) return clock.format(time);
  const end = (length < 24 * 3600 * 1000 ? hour : spanStart).format(time + length);
  return `${spanStart.format(time)}–${end}`;
}

const relative = new Intl.RelativeTimeFormat(nameLocale, { numeric: 'auto' });

/** `5 minutes ago`, or `in 6 days`. */
export function formatAway(time: number, now = Date.now()): string {
  const seconds = Math.round((time - now) / 1000);
  const units = [['day', 86_400], ['hour', 3600], ['minute', 60]] as const;
  for (const [unit, size] of units) {
    if (Math.abs(seconds) >= size) return relative.format(Math.trunc(seconds / size), unit);
  }
  return seconds > 0 ? t('in less than a minute') : t('just now');
}

/** For a text that comes after others in a sentence. */
export const lower = (text: string) => text.charAt(0).toLocaleLowerCase(locale) + text.slice(1);

export function download(name: string, text: string, type = 'application/json') {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
