// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';
import { language, n, t } from './i18n';

/** The server always sends every setting, but accepts fewer. */
type Full<T> = T extends (infer Item)[]
  ? Full<Item>[]
  : T extends object
    ? { [Key in keyof T]-?: Full<T[Key]> }
    : T;

export type Settings = Full<Schemas['AppConfig']>;
export type Endpoint = Settings['endpoints'][number];
export type Mode = Schemas['ModeName'];

/** Where an application is added. Names of applications have no underscore. */
export const newApp = '/apps/_new';

/** What goes with a change besides the settings. */
export type Extras = {
  acme: Schemas['AcmeConsent'] | null;
  certificate: Schemas['CertificateUpload'] | null;
  /** An image, in base64. */
  logo: string | null;
  /** New passwords and secrets. What is not set stays as it is. */
  secrets: Required<Schemas['AppSecrets']>;
};
export const noExtras = (): Extras => ({
  acme: null,
  certificate: null,
  logo: null,
  secrets: { gate_password: null, gate_secret: null, captcha_secret: null },
});

export const modeNames: Record<Mode, string> = {
  block: t('Protect'),
  detect: t('Detect'),
  off: t('Off'),
};

/** Requests per second. Small numbers keep one digit after the comma. */
export const rate = (value: number) => (value < 10 ? Math.round(value * 10) / 10 : Math.round(value));

export const healthy = (app: Schemas['App']) => app.upstreams.filter((item) => item.healthy).length;

export function certificateText({ certificate }: Schemas['App']): string {
  if (!certificate) return t('No HTTPS');
  if (certificate.days_left == null) return t('✕ No certificate yet');
  if (certificate.days_left < 0) return '✕ Expired';
  return `${certificate.days_left < 14 ? '⚠ ' : ''}${n(certificate.days_left, '1 day left', '{count} days left')}`;
}

/** What people paste is often the address of a page. */
export const cleanDomain = (text: string) =>
  text
    .toLowerCase()
    .replace(/^[a-z]+:\/\//, '')
    .replace(/[/?#].*$/, '')
    .replace(/:\d+$/, '');

/** `www.shop.example.com` becomes `shop`. */
export function suggestName(domain: string): string {
  const [first = ''] = domain.replace(/^(\*|www)\./, '').split('.');
  return first
    .replace(/[^a-z0-9-]/g, '')
    .replace(/^-+|-+$/g, '')
    .slice(0, 63);
}

/** 60 becomes "1 minute", 600 becomes "10 minutes". */
export function duration(seconds: number): string {
  const whole = (size: number) => seconds >= size && seconds % size === 0;
  if (whole(86400)) return n(seconds / 86400, '1 day', '{count} days');
  if (whole(3600)) return n(seconds / 3600, '1 hour', '{count} hours');
  if (whole(60)) return n(seconds / 60, '1 minute', '{count} minutes');
  return n(seconds, '1 second', '{count} seconds');
}

/** For texts like "300 requests per minute". Other languages say "per 1 minute". */
export const per = (seconds: number) =>
  language === 'en' ? duration(seconds).replace(/^1 /, '') : duration(seconds);

const words = (text: string) => text.toLowerCase().split(/[^a-z0-9#]+/).filter(Boolean);

/** The often used ones until someone searches. Then names come before other words. */
export function findTechnologies(all: Schemas['TechnologyInfo'][], query: string) {
  if (!query.trim()) return all.filter((item) => item.popular);
  const key = words(query).join('');
  if (!key) return [];
  const starts = (text: string) =>
    words(text).join('').startsWith(key) || words(text).some((word) => word.startsWith(key));
  const names = all.filter((item) => starts(item.title));
  return [...names, ...all.filter((item) => !names.includes(item) && starts(item.also))];
}
