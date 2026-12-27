// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { router } from '../src/lib/router.svelte';
import { serve } from './server';

beforeAll(() => {
  // jsdom does not have these.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event('close'));
  };
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));
});

afterEach(() => {
  cleanup();
  router.go('/');
});

const me = (scopes: string[]) => ({
  body: { name: 'a', role: 'admin', scopes, recovery_codes: 9 },
});
const apps = [{ name: 'shop', domains: ['shop.test'], mode: 'block', upstreams: [] }];
const change = async (label: string, value: string) =>
  fireEvent.input(await screen.findByLabelText(label), { target: { value } });
const press = async (name: string) =>
  fireEvent.click(await screen.findByRole('button', { name }));
const entry = {
  id: 7,
  app: 'shop',
  kind: 'ip',
  list: 'deny',
  value: '203.0.113.7',
  reason: 'scanning',
  owner: 'Ana',
  created: 1,
  expires: null,
  used: 3,
};
const fixed = { ...entry, id: null, value: '198.51.100.0/24', reason: '', owner: '', created: null };
const overview = { body: { entries: [entry, fixed], databases: [] } };
const scopes = ['apps:read', 'access:read', 'access:write'];

test('an address is only refused after its effect was shown', async () => {
  const sent = serve({
    'GET /auth/me': me(scopes),
    'GET /apps': { body: apps },
    'GET /access': overview,
    'POST /access': { body: { entries: [entry], impact: null, warnings: ['This is your address'] } },
  });
  router.go('/protection/access');
  render(App);
  await press('+ IP/CIDR');
  await change('IP or CIDR', '203.0.113.7\n203.0.113.8');
  await change('Reason', 'scanning');
  await press('Preview impact');
  expect(await screen.findByText('This is your address.')).toBeTruthy();
  await press('Apply');
  expect(await screen.findByText('Entries added: 1.')).toBeTruthy();
  const bodies = sent.filter(({ method }) => method === 'POST').map(({ body }) => body);
  const wanted = {
    app: null,
    kind: 'ip',
    list: 'deny',
    values: ['203.0.113.7', '203.0.113.8'],
    csv: null,
    reason: 'scanning',
    expires_hours: 168,
    own_address: null,
  };
  expect(bodies).toEqual([
    { ...wanted, dry_run: true },
    { ...wanted, dry_run: false },
  ]);
});

test('entries of the file cannot be removed here', async () => {
  const sent = serve({
    'GET /auth/me': me(scopes),
    'GET /apps': { body: apps },
    'GET /access': overview,
    'POST /access/remove': { body: { entries: [entry], impact: null, warnings: [] } },
  });
  router.go('/protection/access');
  render(App);
  expect(await screen.findByText(/Written in the configuration file/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Delete 198.51.100.0/24' })).toBeNull();
  await press('Delete 203.0.113.7');
  await press('Delete');
  expect(await screen.findByText('Entries deleted: 1.')).toBeTruthy();
  const bodies = sent.filter(({ method }) => method === 'POST').map(({ body }) => body);
  expect(bodies).toEqual([
    { ids: [7], own_address: null, dry_run: true },
    { ids: [7], own_address: null, dry_run: false },
  ]);
});

test('countries need a database first', async () => {
  serve({ 'GET /auth/me': me(scopes), 'GET /apps': { body: apps }, 'GET /access': overview });
  router.go('/protection/access');
  render(App);
  await press('Countries');
  expect(await screen.findByText(/Install a GeoIP database below first/)).toBeTruthy();
  const add: HTMLButtonElement = screen.getByRole('button', { name: '+ Country' });
  expect(add.disabled).toBe(true);
  // Only an admin can install one.
  expect(screen.queryByLabelText('Upload Country database')).toBeNull();
});
