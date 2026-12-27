// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';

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
  block: 'Protect',
  detect: 'Detect',
  off: 'Off',
};

/** Requests per second. Small numbers keep one digit after the comma. */
export const rate = (value: number) => (value < 10 ? Math.round(value * 10) / 10 : Math.round(value));

export const healthy = (app: Schemas['App']) => app.upstreams.filter((item) => item.healthy).length;

export function certificateText({ certificate }: Schemas['App']): string {
  if (!certificate) return 'No TLS';
  if (certificate.days_left == null) return '✕ No certificate yet';
  if (certificate.days_left < 0) return '✕ Expired';
  return `${certificate.days_left < 14 ? '⚠ ' : ''}${certificate.days_left} days left`;
}
