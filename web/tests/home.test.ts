// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { session } from '../src/lib/session.svelte';
import Home from '../src/pages/home.svelte';
import { serve } from './server';
import { audience, statistics } from './statistics-fixtures';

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
  'GET /statistics/audience': { body: audience },
  'POST /events/search': { body: [] },
};

class Source {
  readyState = 0;
  close() {}
}
beforeEach(() => vi.stubGlobal('EventSource', Source));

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

test('shows where traffic comes from, and what was blocked', async () => {
  serve({ ...rest, 'GET /health': { body: health } });
  render(Home);
  const access = await screen.findByRole('list', { name: 'Requests by country' });
  expect(access.textContent).toMatch(/Indonesia\s*700\s*70%.*Singapore\s*100\s*10%/s);
  expect(screen.getByText(/200 from unknown locations/)).toBeTruthy();
  await fireEvent.click(screen.getByRole('radio', { name: 'Blocked' }));
  const blocked = screen.getByRole('list', { name: 'Blocked requests by country' });
  expect(blocked.textContent).toMatch(/Singapore\s*90\s*90%.*Indonesia/s);
  // Leads to the attacks from there.
  const place = screen.getByRole('link', { name: 'Singapore' });
  expect(place.getAttribute('href')).toBe('/activity#country=SG&action=blocked&hours=24');
  expect(screen.getByText('381')).toBeTruthy();
  expect(screen.getByText('/products')).toBeTruthy();
});

test('says what the map needs when countries are not known', async () => {
  serve({
    ...rest,
    'GET /health': { body: health },
    'GET /statistics/audience': { body: { ...audience, country_database: false, countries: [] } },
  });
  render(Home);
  // Only an admin can install one.
  expect(await screen.findByText(/An admin can install one/)).toBeTruthy();
  session.me = { name: 'a', role: 'admin', scopes: ['config:write'], apps: [] };
  const link = await screen.findByRole('link', { name: 'Install a database' });
  expect(link.getAttribute('href')).toBe('/protection/access');
  session.me = undefined;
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
    'Review: ⚑ Possibly blocked by mistake: 2',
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
