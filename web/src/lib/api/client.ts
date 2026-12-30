// SPDX-License-Identifier: AGPL-3.0-only
import createClient from 'openapi-fetch';
import type { components, paths } from './schema';
import { language, t } from '../i18n';
import { said } from '../server-text';

export type Schemas = components['schemas'];

export const api = createClient<paths>({
  baseUrl: `${location.origin}/`,
  // Looked up per call, so tests can replace it.
  fetch: (request) => fetch(request),
});

/** Why the server did not do something, in the language of the user. */
export class Refused extends Error {
  constructor(
    message: string,
    readonly status: number,
  ) {
    super(message);
  }
}

type Result<T> = { data?: T; error?: unknown; response: Response };

const listeners = new Set<() => void>();

/** Called when the server no longer accepts the session. */
export function onSessionEnd(listener: () => void) {
  listeners.add(listener);
}

/** The answer of a request, or an error with a message that can be shown. */
export async function ask<T>(request: Promise<Result<T>>): Promise<T> {
  let result: Result<T>;
  try {
    result = await request;
  } catch {
    throw new Refused(t('Cannot reach the server. Check that the rakitra-waf service is running.'), 0);
  }
  const { data, error, response } = result;
  if (response.ok) return data as T;
  if (response.status === 401) listeners.forEach((listener) => listener());
  const text = (error as { error?: string } | undefined)?.error;
  throw new Refused(text ? sentence(said(text)) : t('The server answered HTTP {status}.', { status: response.status }), response.status);
}

const fullStop = { zh: '。', hi: '।' }[language as string] ?? '.';
/** The server leaves out the capital letter and the full stop. */
export function sentence(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1) + (/[.!?。！？।]$/.test(text) ? '' : fullStop);
}

export const message = (error: unknown): string =>
  error instanceof Refused ? error.message : t('Something went wrong on this page. Reload the page.');
