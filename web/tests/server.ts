// SPDX-License-Identifier: AGPL-3.0-only
import { vi } from 'vitest';

type Answer = { status?: number; body: unknown };
export type Sent = { method: string; path: string; body: unknown };

/** Answers requests by `METHOD /path`, and remembers them. */
export function serve(routes: Record<string, Answer | ((body: unknown) => Answer)>): Sent[] {
  const sent: Sent[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn(async (request: Request) => {
      const path = new URL(request.url).pathname.replace('/api/v1', '');
      const text = await request.text();
      const body: unknown = text ? JSON.parse(text) : undefined;
      sent.push({ method: request.method, path, body });
      const route = routes[`${request.method} ${path}`];
      if (!route) throw new Error(`Unexpected ${request.method} ${path}`);
      const answer = typeof route === 'function' ? route(body) : route;
      return Response.json(answer.body, { status: answer.status ?? 200 });
    }),
  );
  return sent;
}
