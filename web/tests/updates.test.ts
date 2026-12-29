// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { router } from '../src/lib/router.svelte';
import { serve } from './server';

beforeAll(() => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));
});

afterEach(() => {
  cleanup();
  router.go('/');
});

const me = { body: { name: 'a', role: 'admin', scopes: ['update:write'], apps: [], recovery_codes: 9 } };
const found = {
  version: '0.1.0',
  target: 'linux-x86_64',
  trusted: true,
  source: 'https://releases.test',
  available: { version: '0.2.0', notes: 'Fixes.', bytes: 30_000_000 },
  pending: null,
};

test('a found release is downloaded when asked', async () => {
  const sent = serve({
    'GET /auth/me': me,
    'GET /updates': { body: found },
    'POST /updates/download': () => ({ body: found.available }),
    'GET /alerts': { body: [] },
  });
  router.go('/server/updates');
  render(App);
  await fireEvent.click(await screen.findByRole('button', { name: 'Download and prepare' }));
  await screen.findByText(/Version 0\.2\.0 is ready/);
  expect(sent.some((request) => request.path === '/updates/download')).toBe(true);
});
