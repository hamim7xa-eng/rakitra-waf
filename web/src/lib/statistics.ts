// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';
import { formatNumber } from './format';
import { detectorNames } from './rules';
import { locale, nameLocale, t } from './i18n';

export type Statistics = Schemas['Statistics'];

export const periods = [
  { value: '1', label: t('1 hour') },
  { value: '24', label: t('24 hours') },
  { value: '168', label: t('7 days') },
  { value: '720', label: t('30 days') },
];

export const categoryNames: Record<string, string> = {
  ...detectorNames,
  access: t('IPs and countries'),
  limit: t('Size limits'),
  rate: t('Rate limits'),
  login: t('Login protection'),
  bot: t('Bot'),
  custom: t('Custom rules'),
  removed: t('Deleted rules'),
};

const compact = new Intl.NumberFormat(nameLocale, { notation: 'compact', maximumFractionDigits: 1 });
/** Numbers for tiles and axes: `9,876`, and `1.2M`. */
export const short = (value: number) =>
  value < 10_000 ? formatNumber(value) : compact.format(value);

/** Part of a whole: `79%`, `0.04%`. */
export function share(part: number, whole: number): string {
  if (!whole || !part) return '0%';
  const percent = (part / whole) * 100;
  if (percent < 0.01) return '<0.01%';
  return `${percent.toLocaleString(locale, { maximumSignificantDigits: percent < 1 ? 1 : percent < 99.5 ? 2 : 3 })}%`;
}

const region = new Intl.DisplayNames(nameLocale, { type: 'region' });
export function countryName(code: string): string {
  try {
    return region.of(code) ?? code;
  } catch {
    return code;
  }
}

export function milliseconds(value: number | undefined): string {
  if (value === undefined) return '-';
  const digits = value < 1 ? 3 : value < 10 ? 1 : 0;
  return t('{value} ms', { value: value.toLocaleString(locale, { maximumFractionDigits: digits }) });
}

/** Compared with the period before, which may not be known. */
export function change(now: number, before: number | undefined): string {
  if (!before) return '';
  const percent = Math.round(((now - before) / before) * 100);
  if (percent === 0) return t('no change');
  return `${percent > 0 ? '▲' : '▼'} ${formatNumber(Math.abs(percent))}%`;
}

/** The smallest round number that is not below the value, for the top of an axis. */
export function roundUp(value: number): number {
  if (value <= 2) return 2;
  const unit = 10 ** Math.floor(Math.log10(value));
  const step = [1, 2, 4, 5, 8, 10].find((step) => step * unit >= value) ?? 10;
  return step * unit;
}

/** Leaves out the last point while its time is not over, because it would look like a drop. */
export function finished<T extends { time: number; requests: number }>(
  points: T[],
  step: number,
  until: number,
): T[] {
  const last = points.at(-1);
  if (!last || last.time + step <= until) return points;
  const earlier = points.slice(0, -1);
  return earlier.some((point) => point.requests > 0) ? earlier : points;
}

/** The series as a table for spreadsheets. All cells are numbers or dates. */
export function toCsv({ series }: Statistics): string {
  const rows = series.map((point) => [
    new Date(point.time).toISOString(),
    point.requests,
    point.blocked,
    point.flagged,
    point.client_errors,
    point.server_errors,
  ]);
  const head = ['time', 'requests', 'blocked', 'flagged', 'error_4xx', 'error_5xx'];
  return [head, ...rows].map((row) => row.join(',') + '\r\n').join('');
}

type EventFilter = {
  category?: string;
  rule?: string;
  client?: string;
  country?: string;
  /** `blocked` or `flagged`. */
  action?: string;
  app?: string;
  /** Id of an incident. */
  incident?: string;
  hours?: number;
};

/** Leads to the events of a filter. The part after `#` is not sent to any server or log. */
export function eventsPath(filter: EventFilter): string {
  const known = Object.entries(filter).filter(([, value]) => value);
  const text = new URLSearchParams(known.map(([name, value]) => [name, String(value)]));
  return `/activity#${text}`;
}
