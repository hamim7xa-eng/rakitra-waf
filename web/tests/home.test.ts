// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import Home from '../src/pages/home.svelte';
import { serve } from './server';
import { statistics } from './statistics-fixtures';

const health = { status: 'ok', version: '0.1.0', uptime_seconds: 7200, apps: 1 };
const app = {
  name: 'shop',
  domains: [],
  mode: 'block',
  requests_per_second: 3.14,
  blocked: 1204,
  upstreams: [{ address: 'a', backup: false, healthy: true, active: 0 }],
};
const down = { ...app, upstreams: [{ ...app.upstreams[0], healthy: false }] };
const rest = {
  'GET /false-positives': { body: [] },
  'GET /readiness': { body: [] },
  'GET /apps': { body: [app] },
  'GET /statistics': { body: statistics },
};

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test('shows the state, the numbers and the applications', async () => {
  serve({ ...rest, 'GET /health': { body: health } });
  render(Home);
  expect(await screen.findByText('Everything is protected')).toBeTruthy();
  expect(screen.getByText(/Uptime: 2 h/)).toBeTruthy();
  expect(await screen.findByText('1.2M')).toBeTruthy();
  expect(screen.getByText('▲ 20%')).toBeTruthy();
  expect(screen.getByText('3.1 ms')).toBeTruthy();
  const attack = screen.getByRole('link', { name: 'SQL injection' });
  expect(attack.getAttribute('href')).toBe('/activity#category=sql_injection&hours=24');
  expect(screen.getByRole('cell', { name: '3.1' })).toBeTruthy();
  expect(screen.getByRole('cell', { name: '1,204' })).toBeTruthy();
});

test('puts the most urgent task first', async () => {
  serve({
    ...rest,
    'GET /health': { body: health },
    'GET /apps': { body: [down] },
    'GET /false-positives': { body: [{}, {}] },
  });
  render(Home);
  expect(await screen.findByText('Applications offline: 1')).toBeTruthy();
  const buttons = await screen.findAllByRole('button', { name: /^(Check|Review): / });
  expect(buttons.map((button) => button.getAttribute('aria-label'))).toEqual([
    'Check: ✕ Upstream for shop is not responding',
    'Review: ⚑ Possible false positive groups: 2',
  ]);
});

test('explains a lost connection and can retry', async () => {
  let lost = true;
  serve({
    ...rest,
    'GET /health': () => {
      if (lost) throw new TypeError('network');
      return { body: health };
    },
  });
  render(Home);
  expect((await screen.findByRole('alert')).textContent).toContain('Cannot reach');
  lost = false;
  await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  expect(await screen.findByText('Everything is protected')).toBeTruthy();
  expect(screen.queryByRole('alert')).toBeNull();
});
